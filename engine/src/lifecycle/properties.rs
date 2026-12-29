//! Object field access, visibility slots and alias transitions.
use super::direct_links::{binding, BindingKind};
use super::{ByteString, Heap, HeapError, Node, ObjectId, ReferenceId, Value};
impl Heap {
    /// Borrow ordered fields for bounded semantic comparison; never expose mutable storage.
    pub(crate) fn comparison_fields(
        &self,
        object: ObjectId,
    ) -> Result<(u16, &[(ByteString, Value)]), HeapError> {
        match self.node(object.0)? {
            Node::Object { class, fields, .. } => Ok((*class, fields.as_slice())),
            Node::Throwable(data) => Ok((data.class().class_tag(), &[])),
            _ => Err(HeapError::WrongKind),
        }
    }
    pub fn property(&self, object: ObjectId, name: &[u8]) -> Result<Option<&Value>, HeapError> {
        self.property_at(object, name, None)
    }
    // Only the VM can supply a checked slot. Dynamic objects and public API
    // callers retain name lookup. Never fall back to a different owner's slot.
    fn field_position(
        fields: &[(ByteString, Value)],
        name: &[u8],
        slot: Option<u8>,
    ) -> Result<Option<usize>, HeapError> {
        if let Some(slot) = slot {
            let index = usize::from(slot);
            return fields
                .get(index)
                .filter(|(key, _)| key.as_bytes() == name)
                .map(|_| Some(index))
                .ok_or(HeapError::WrongKind);
        }
        Ok(fields.iter().position(|(key, _)| key.as_bytes() == name))
    }
    pub(crate) fn property_at(
        &self,
        object: ObjectId,
        name: &[u8],
        slot: Option<u8>,
    ) -> Result<Option<&Value>, HeapError> {
        match self.node(object.0)? {
            Node::Object { class, fields, .. } => {
                self.class_lookup_fields(*class, fields.len(), name)?;
                Self::field_position(fields, name, slot)?
                    .map(|i| self.dereference(&fields[i].1))
                    .transpose()
            }
            Node::Throwable(_) => Ok(None),
            _ => Err(HeapError::WrongKind),
        }
    }
    /// VM-only access, including write-through to the existing reference cell.
    /// The caller may publish only validated execution-local values, as for reference_value_mut.
    pub(crate) fn property_value_mut(
        &mut self,
        object: ObjectId,
        name: &[u8],
        slot: Option<u8>,
    ) -> Result<Option<&mut Value>, HeapError> {
        self.class_lookup(object, name)?;
        let (pos, reference) = match self.node(object.0)? {
            Node::Object { fields, .. } => match Self::field_position(fields, name, slot)? {
                Some(pos) => (pos, binding(&fields[pos].1)),
                None => return Ok(None),
            },
            _ => return Err(HeapError::WrongKind),
        };
        if let Some(id) = reference {
            return self.reference_value_mut(id).map(Some);
        }
        match self.node_mut(object.0)? {
            Node::Object { fields, .. } => Ok(fields.get_mut(pos).map(|(_, v)| v)),
            _ => Err(HeapError::WrongKind),
        }
    }
    pub(crate) fn shallow_clone(&mut self, object: ObjectId) -> Result<ObjectId, HeapError> {
        if let Node::Closure {
            function,
            scope,
            captures,
        } = self.node(object.0)?
        {
            self.charge_class_work(captures.len() + 1)?;
            let mut copy = Vec::new();
            copy.try_reserve_exact(captures.len())
                .map_err(|_| HeapError::Allocation)?;
            for (slot, value) in captures {
                copy.push((*slot, value.share()));
            }
            return self
                .insert(Node::Closure {
                    function: *function,
                    scope: *scope,
                    captures: copy,
                })
                .map(ObjectId);
        }
        let Node::Object {
            class,
            fields,
            unset_declared,
        } = self.node(object.0)?
        else {
            return Err(HeapError::WrongKind);
        };
        self.charge_class_work(fields.len() + 1)?;
        let mut copy = Vec::new();
        copy.try_reserve_exact(fields.len())
            .map_err(|_| HeapError::Allocation)?;
        for (key, value) in fields {
            // Shared reference cells need link accounting on insertion.
            if matches!(value, Value::Reference(_)) {
                return Err(HeapError::WrongKind);
            }
            copy.push((key.share(), value.share()));
        }
        self.insert(Node::Object {
            class: *class,
            fields: copy,
            unset_declared: *unset_declared,
        })
        .map(ObjectId)
    }
    /// Dynamic binary property names; no class hooks or typed property rules yet.
    pub fn set_property(
        &mut self,
        object: ObjectId,
        name: &ByteString,
        value: &Value,
    ) -> Result<(), HeapError> {
        self.set_property_permitted(object, name, value, false, None)
    }
    pub(crate) fn set_property_permitted(
        &mut self,
        object: ObjectId,
        name: &ByteString,
        value: &Value,
        dynamic: bool,
        slot: Option<u8>,
    ) -> Result<(), HeapError> {
        self.class_lookup(object, name.as_bytes())?;
        let next = self.checked_assignment(value)?;
        let field_limit = self.limits.fields;
        match self.node_mut(object.0)? {
            Node::Object {
                class,
                fields,
                unset_declared,
            } => {
                if let Some(i) = Self::field_position(fields, name.as_bytes(), slot)? {
                    let v = &mut fields[i].1;
                    if let Some(bit) = 1u64.checked_shl(i as u32) {
                        *unset_declared &= !bit;
                    }
                    if let Value::Reference(id) = v {
                        let id = *id;
                        return self.write_cell(id, next);
                    }
                    *v = next;
                    return Ok(());
                }
                if *class != 0 && !dynamic {
                    return Err(HeapError::WrongKind);
                }
                if fields.len() >= field_limit {
                    return Err(HeapError::Limit);
                }
                fields.try_reserve(1).map_err(|_| HeapError::Allocation)?;
                fields.push((name.share(), next));
                Ok(())
            }
            _ => Err(HeapError::WrongKind),
        }
    }
    /// Bind a property to a checked reference cell, replacing (not writing through) its old binding.
    pub(crate) fn bind_property(
        &mut self,
        object: ObjectId,
        name: &ByteString,
        id: ReferenceId,
    ) -> Result<(), HeapError> {
        self.bind_property_at(object, name, id, None)
    }
    pub(crate) fn bind_property_at(
        &mut self,
        object: ObjectId,
        name: &ByteString,
        id: ReferenceId,
        slot: Option<u8>,
    ) -> Result<(), HeapError> {
        self.class_lookup(object, name.as_bytes())?;
        self.direct_reference_links(id)?;
        let limit = self.limits.fields;
        let (position, old) = match self.node_mut(object.0)? {
            Node::Object { class, fields, .. } => {
                if let Some(i) = Self::field_position(fields, name.as_bytes(), slot)? {
                    (Some(i), binding(&fields[i].1))
                } else {
                    if *class != 0 {
                        return Err(HeapError::WrongKind);
                    }
                    if fields.len() >= limit {
                        return Err(HeapError::Limit);
                    }
                    fields.try_reserve(1).map_err(|_| HeapError::Allocation)?;
                    (None, None)
                }
            }
            _ => return Err(HeapError::WrongKind),
        };
        self.transition_direct_link(BindingKind::Property, old, Some(id))?;
        match self.node_mut(object.0)? {
            Node::Object { fields, .. } => {
                if let Some(i) = position {
                    fields[i].1 = Value::Reference(id);
                } else {
                    fields.push((name.share(), Value::Reference(id)));
                }
                Ok(())
            }
            _ => Err(HeapError::WrongKind),
        }
    }
    /// Create or reuse a reference to a simple property. Missing stdClass properties start at null.
    #[cfg(test)]
    pub(crate) fn reference_property(
        &mut self,
        object: ObjectId,
        name: &ByteString,
    ) -> Result<ReferenceId, HeapError> {
        self.reference_property_at(object, name, None)
    }
    pub(crate) fn reference_property_at(
        &mut self,
        object: ObjectId,
        name: &ByteString,
        slot: Option<u8>,
    ) -> Result<ReferenceId, HeapError> {
        self.class_lookup(object, name.as_bytes())?;
        let limit = self.limits.fields;
        let raw = match self.node_mut(object.0)? {
            Node::Object { class, fields, .. } => {
                match Self::field_position(fields, name.as_bytes(), slot)? {
                    Some(i) => fields[i].1.share(),
                    None => {
                        if *class != 0 {
                            return Err(HeapError::WrongKind);
                        }
                        if fields.len() >= limit {
                            return Err(HeapError::Limit);
                        }
                        fields.try_reserve(1).map_err(|_| HeapError::Allocation)?;
                        Value::Null
                    }
                }
            }
            _ => return Err(HeapError::WrongKind),
        };
        let id = self.reference_for(&raw)?;
        self.bind_property_at(object, name, id, slot)?;
        Ok(id)
    }
    // Keep the declared layout and distinguish unset typed fields from fields
    // that have never been initialized. Only the former can invoke __get.
    pub(crate) fn explicitly_unset(
        &self,
        object: ObjectId,
        name: &[u8],
        slot: Option<u8>,
    ) -> Result<bool, HeapError> {
        match self.node(object.0)? {
            Node::Object {
                class,
                fields,
                unset_declared,
            } => {
                if *unset_declared == 0 {
                    return Ok(false);
                }
                self.class_lookup_fields(*class, fields.len(), name)?;
                Ok(Self::field_position(fields, name, slot)?.is_some_and(|i| {
                    1u64.checked_shl(i as u32)
                        .is_some_and(|bit| unset_declared & bit != 0)
                }))
            }
            _ => Ok(false),
        }
    }
    pub(crate) fn unset_declared(
        &mut self,
        object: ObjectId,
        name: &[u8],
        slot: Option<u8>,
    ) -> Result<(), HeapError> {
        self.class_lookup(object, name)?;
        let (index, old) = match self.node(object.0)? {
            Node::Object { fields, .. } => Self::field_position(fields, name, slot)?
                .map(|i| (i, binding(&fields[i].1)))
                .ok_or(HeapError::WrongKind)?,
            _ => return Err(HeapError::WrongKind),
        };
        let bit = 1u64.checked_shl(index as u32).ok_or(HeapError::Limit)?;
        self.transition_direct_link(BindingKind::Property, old, None)?;
        match self.node_mut(object.0)? {
            Node::Object {
                fields,
                unset_declared,
                ..
            } => {
                fields[index].1 = Value::Undefined;
                *unset_declared |= bit;
                Ok(())
            }
            _ => Err(HeapError::WrongKind),
        }
    }
    pub(crate) fn unset_property(
        &mut self,
        object: ObjectId,
        name: &[u8],
    ) -> Result<(), HeapError> {
        if self.object_class(object)? != 0 {
            return Err(HeapError::WrongKind);
        }
        let (position, old) = match self.node(object.0)? {
            Node::Object { fields, .. } => match fields
                .iter()
                .enumerate()
                .find(|(_, (k, _))| k.as_bytes() == name)
            {
                Some((i, (_, value))) => (i, binding(value)),
                None => return Ok(()),
            },
            _ => return Err(HeapError::WrongKind),
        };
        self.transition_direct_link(BindingKind::Property, old, None)?;
        match self.node_mut(object.0)? {
            Node::Object { fields, .. } => {
                fields.remove(position);
                Ok(())
            }
            _ => Err(HeapError::WrongKind),
        }
    }
}
