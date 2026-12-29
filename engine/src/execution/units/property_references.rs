//! Typed property references carry the constraints of their live owners.
//! Check every constraint before updating the shared cell.
use super::*;
use crate::ReferenceId;

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Owner {
    object: ObjectId,
    field: String,
}

impl Request {
    pub(super) fn property_reference_id(
        &self,
        object: ObjectId,
        field: &str,
    ) -> Option<ReferenceId> {
        let (_, fields) = self.heap.comparison_fields(object).ok()?;
        fields.iter().find_map(|(name, value)| {
            if name.as_bytes() != field.as_bytes() {
                return None;
            }
            if let V::Reference(reference) = value {
                Some(*reference)
            } else {
                None
            }
        })
    }

    pub(super) fn note_property_reference(
        &mut self,
        object: ObjectId,
        field: &str,
        cell: ReferenceId,
    ) {
        if self.lazy_type(object, field).is_none() {
            return;
        }
        let owners = self.property_references.entry(cell).or_default();
        if !owners
            .iter()
            .any(|owner| owner.object == object && owner.field == field)
        {
            owners.push(Owner {
                object,
                field: field.into(),
            });
        }
    }

    fn reference_owners(&self, cell: ReferenceId) -> Vec<Owner> {
        self.property_references
            .get(&cell)
            .map_or_else(Vec::new, |owners| {
                owners
                    .iter()
                    .filter(|owner| {
                        self.property_reference_id(owner.object, &owner.field) == Some(cell)
                    })
                    .cloned()
                    .collect()
            })
    }

    fn property_contract_name(&self, owner: &Owner) -> R<(String, String)> {
        let class = self.object_class(&V::Object(owner.object))?;
        let declaration = self
            .reflected_property_owner(&class, &owner.field)
            .map_or(class.as_str(), |decl| decl.declared.as_str());
        let contract = self
            .lazy_type(owner.object, &owner.field)
            .ok_or("missing property contract")?;
        Ok((format!("{declaration}::${}", owner.field), contract.into()))
    }

    fn same_scalar(left: &V, right: &V) -> R<bool> {
        if matches!((left,right),(V::Array(a),V::Array(b)) if a.shares_storage(b))
            || matches!((left,right),(V::Undefined,V::Undefined) | (V::Null,V::Null))
            || matches!((left,right),(V::Object(a),V::Object(b)) if a == b)
            || matches!((left,right),(V::Float(a),V::Float(b)) if a.to_bits() == b.to_bits())
        {
            return Ok(true);
        }
        expr::binary("===", left, right).and_then(|equal| yes(&equal))
    }

    pub(super) fn assign_tracked_reference(&mut self, cell: ReferenceId, input: &V) -> R<()> {
        if !self.property_references.contains_key(&cell) {
            return self
                .heap
                .assign_reference(cell, input)
                .map_err(|_| "reference assignment".into());
        }
        let original = self
            .heap
            .dereference(input)
            .map_err(|_| "typed reference value")?
            .share();
        let owners = self.reference_owners(cell);
        let mut checked: Option<(V, &Owner)> = None;
        for owner in &owners {
            let Some(value) = self.convert_field(owner.object, &owner.field, original.share())?
            else {
                let (name, contract) = self.property_contract_name(owner)?;
                let kind = self.value_type(&original)?;
                return self.native_exception(
                    "TypeError",
                    format!(
                    "Cannot assign {kind} to reference held by property {name} of type {contract}"
                ),
                );
            };
            if let Some((previous, first)) = &checked {
                if !Self::same_scalar(previous, &value)? {
                    let (name_a, type_a) = self.property_contract_name(first)?;
                    let (name_b, type_b) = self.property_contract_name(owner)?;
                    let kind = self.value_type(&original)?;
                    return self.native_exception("TypeError",format!(
                        "Cannot assign {kind} to reference held by property {name_a} of type {type_a} and property {name_b} of type {type_b}, as this would result in an inconsistent type conversion"
                    ));
                }
            } else {
                checked = Some((value, owner));
            }
        }
        let payload = checked.as_ref().map_or(&original, |(value, _)| value);
        self.heap
            .assign_reference(cell, payload)
            .map_err(|_| "typed reference assignment".into())
    }

    pub(super) fn bind_tracked_property(
        &mut self,
        object: ObjectId,
        field: &str,
        cell: ReferenceId,
    ) -> R<()> {
        let original = self
            .heap
            .dereference(&V::Reference(cell))
            .map_err(|_| "property alias source")?
            .share();
        let normalized = self.checked_field_value(object, field, original.share())?;
        if !Self::same_scalar(&original, &normalized)? {
            if let Some(previous) = self.reference_owners(cell).first() {
                let first = self.property_contract_name(previous)?;
                let owner = self.property_contract_name(&Owner {
                    object,
                    field: field.into(),
                })?;
                let actual = self.value_type(&original)?;
                return self.native_exception("TypeError",format!(
                    "Reference with value of type {actual} held by property {} of type {} is not compatible with property {} of type {}",
                    first.0, first.1, owner.0, owner.1
                ));
            }
        }
        let name = bytes(field)?;
        self.heap
            .bind_property(object, &name, cell)
            .map_err(|_| "property alias")?;
        self.note_property_reference(object, field, cell);
        if !Self::same_scalar(&original, &normalized)? {
            self.heap
                .assign_reference(cell, &normalized)
                .map_err(|_| "property alias coercion")?;
        }
        Ok(())
    }

    pub(super) fn prune_property_references(&mut self) {
        let heap = &self.heap;
        self.property_references.retain(|cell, owners| {
            owners.retain(|owner| {
                heap.comparison_fields(owner.object)
                    .is_ok_and(|(_, fields)| {
                        fields.iter().any(|(name, value)| {
                            name.as_bytes() == owner.field.as_bytes()
                                && matches!(value,V::Reference(reference) if reference==cell)
                        })
                    })
            });
            !owners.is_empty()
        });
    }
}
