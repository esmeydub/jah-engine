//! Typed property references carry the constraints of their live owners.
//! Check every constraint before updating the shared cell.
use super::*;
use crate::ReferenceId;

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Owner {
    Object { object: ObjectId, field: String },
    Static { class: String, field: String },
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
        if self.declared_field_contract(object, field).is_none() {
            return;
        }
        self.note_reference(cell, Owner::Object { object, field: field.into() });
    }

    pub(super) fn inherit_cloned_property_references(&mut self, clone: ObjectId) -> R<()> {
        let (_, fields) = self.heap.comparison_fields(clone).map_err(|_| "cloned property slots")?;
        self.work = self.work.checked_sub(fields.len()).ok_or("cloned property reference work")?;
        let references: Vec<_> = fields.iter().filter_map(|(name, value)| match value {
            V::Reference(cell) => Some((name.share(), *cell)),
            _ => None,
        }).collect();
        for (field, cell) in references {
            let field = std::str::from_utf8(field.as_bytes()).map_err(|_| "cloned field name")?;
            self.note_property_reference(clone, field, cell);
        }
        Ok(())
    }

    pub(super) fn note_static_reference(&mut self, class: &str, field: &str, cell: ReferenceId) {
        if self.static_contract(class, field).is_some() {
            self.note_reference(cell, Owner::Static { class: class.into(), field: field.into() });
        }
    }

    fn note_reference(&mut self, cell: ReferenceId, owner: Owner) {
        let owners = self.property_references.entry(cell).or_default();
        if !owners.contains(&owner) {
            owners.push(owner);
        }
    }

    fn reference_owners(&self, cell: ReferenceId) -> Vec<Owner> {
        self.property_references.get(&cell).map_or_else(Vec::new, |owners| {
            owners.iter().filter(|owner| {
                match owner {
                    Owner::Object { object, field } => self.property_reference_id(*object, field) == Some(cell),
                    Owner::Static { class, field } => matches!(
                        self.classes.get(class).and_then(|class| class.statics.get(field)),
                        Some(V::Reference(reference)) if *reference == cell
                    ),
                }
            }).cloned().collect()
        })
    }

    fn property_contract_name(&self, owner: &Owner) -> R<(String, String)> {
        match owner {
            Owner::Object { object, field } => self.field_contract_label(*object, field),
            Owner::Static { class, field } => {
                let declaration = &self.classes.get(class).ok_or("static property owner")?.declared;
                let contract = self.static_contract(class, field).ok_or("missing static contract")?;
                Ok((format!("{declaration}::${field}"), contract.label()))
            }
        }
    }

    fn property_rejects_float(&self, owner: &Owner) -> bool {
        match owner {
            Owner::Object { object, field } => self.declared_field_contract(*object, field)
                .is_some_and(|(contract, _)| !contract.permits("float") && !contract.permits("mixed")),
            Owner::Static { class, field } => self.static_contract(class, field)
                .is_some_and(|contract| !contract.permits_float()),
        }
    }

    pub(super) fn check_property_increment(
        &mut self, owner: Option<Owner>, cell: Option<ReferenceId>, value: &V, increment: bool,
    ) -> R<()> {
        let (operation, bound) = match (value, increment) {
            (V::Int(i64::MAX), true) => ("increment", "maximal"),
            (V::Int(i64::MIN), false) => ("decrement", "minimal"),
            _ => return Ok(()),
        };
        let owner = if let Some(cell) = cell {
            self.reference_owners(cell).into_iter().find(|owner| self.property_rejects_float(owner))
        } else {
            owner.filter(|owner| self.property_rejects_float(owner))
        };
        if let Some(owner) = owner {
            let (name, contract) = self.property_contract_name(&owner)?;
            let target = if cell.is_some() { "a reference held by property" } else { "property" };
            return self.native_exception("TypeError", format!(
                "Cannot {operation} {target} {name} of type {contract} past its {bound} value"
            ));
        }
        Ok(())
    }

    pub(super) fn incompatible_property_value<T>(&mut self, owner: &Owner, original: &V, reference: bool) -> R<T> {
        let (name, contract) = self.property_contract_name(owner)?;
        let kind = self.value_type(original)?;
        let target = if reference { "reference held by property" } else { "property" };
        self.native_exception("TypeError", format!("Cannot assign {kind} to {target} {name} of type {contract}"))
    }

    fn reference_conversion(&mut self, owner: &Owner, original: &V) -> R<Option<V>> {
        match owner {
            Owner::Object { object, field } => self.convert_field(*object, field, original.share()),
            Owner::Static { class, field } => self.convert_static(class, field, original, self.call_trace.site_strict()),
        }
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
            let Some(value) = self.reference_conversion(owner, &original)? else {
                return self.incompatible_property_value(owner, &original, true);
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
        let owner = Owner::Object { object, field: field.into() };
        let changed = self.check_typed_binding(cell, &owner, &original, &normalized)?;
        let name = bytes(field)?;
        self.heap
            .bind_property(object, &name, cell)
            .map_err(|_| "property alias")?;
        self.note_property_reference(object, field, cell);
        if changed {
            self.heap.assign_reference(cell, &normalized).map_err(|_| "property alias coercion")?;
        }
        Ok(())
    }

    pub(super) fn check_typed_binding(&mut self, cell: ReferenceId, owner: &Owner, original: &V, normalized: &V) -> R<bool> {
        if Self::same_scalar(original, normalized)? {
            return Ok(false);
        }
        if let Some(previous) = self.reference_owners(cell).first() {
            let previous = self.property_contract_name(previous)?;
            let owner = self.property_contract_name(owner)?;
            let actual = self.value_type(original)?;
            return self.native_exception("TypeError", format!(
                "Reference with value of type {actual} held by property {} of type {} is not compatible with property {} of type {}",
                previous.0, previous.1, owner.0, owner.1,
            ));
        }
        Ok(true)
    }

    pub(super) fn prune_property_references(&mut self) {
        let heap = &self.heap;
        let classes = &self.classes;
        self.property_references.retain(|cell, owners| {
            owners.retain(|owner| match owner {
                Owner::Object { object, field } => heap.comparison_fields(*object).is_ok_and(|(_, fields)| {
                    fields.iter().any(|(name, value)| name.as_bytes() == field.as_bytes()
                        && matches!(value, V::Reference(reference) if reference == cell))
                }),
                Owner::Static { class, field } => matches!(
                    classes.get(class).and_then(|class| class.statics.get(field)),
                    Some(V::Reference(reference)) if reference == cell
                ),
            });
            !owners.is_empty()
        });
    }
}
