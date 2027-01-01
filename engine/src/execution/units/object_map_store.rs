//! Identity lookup with insertion-order traversal. Removing or updating an
//! entry changes both indexes before the next iterator read.
use super::*;
use std::collections::BTreeMap;
use std::ops::Bound::{Excluded, Unbounded};

struct Entry {
    key: V,
    value: V,
    order: u64,
}

#[derive(Default)]
pub(super) struct Store {
    entries: Map<ObjectId, Entry>,
    order: BTreeMap<u64, ObjectId>,
    next_order: u64,
}

impl Store {
    pub(super) fn duplicate(&self) -> R<Self> {
        let mut copy = Self::default();
        for (id, _, value) in self.entries() {
            copy.set(id, value.share())?;
        }
        Ok(copy)
    }

    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(super) fn get(&self, id: ObjectId) -> Option<&V> {
        self.entries.get(&id).map(|entry| &entry.value)
    }

    pub(super) fn set(&mut self, id: ObjectId, value: V) -> R<()> {
        if let Some(entry) = self.entries.get_mut(&id) {
            entry.value = value;
            return Ok(());
        }
        let order = self.next_order;
        self.next_order = order.checked_add(1).ok_or("object map order limit")?;
        self.entries.insert(
            id,
            Entry {
                key: V::Object(id),
                value,
                order,
            },
        );
        self.order.insert(order, id);
        Ok(())
    }

    pub(super) fn remove(&mut self, id: ObjectId) {
        if let Some(entry) = self.entries.remove(&id) {
            self.order.remove(&entry.order);
        }
    }

    pub(super) fn retain(&mut self, mut keep: impl FnMut(ObjectId) -> bool) {
        self.entries.retain(|&id, entry| {
            if keep(id) {
                return true;
            }
            self.order.remove(&entry.order);
            false
        });
    }

    pub(super) fn entries(&self) -> impl Iterator<Item = (ObjectId, &V, &V)> {
        self.order.values().map(|&id| {
            let entry = &self.entries[&id];
            (id, &entry.key, &entry.value)
        })
    }

    fn after(&self, position: Option<u64>) -> Option<(u64, ObjectId, &V)> {
        let next = match position {
            None => self.order.first_key_value(),
            Some(position) => self.order.range((Excluded(position), Unbounded)).next(),
        };
        next.map(|(&order, &id)| (order, id, &self.entries[&id].value))
    }
}

pub(super) struct Cursor {
    pub(super) owner: V,
    order: Option<u64>,
    by_reference: bool,
    weak: bool,
    index: i64,
}

impl Request {
    pub(super) fn bind_weak_map_value(&mut self, owner: ObjectId, key: V) -> R<crate::ReferenceId> {
        let value = self.call_object_map(owner, "WeakMap", "offsetGet", &[key.share()])?;
        if let V::Reference(cell) = value {
            return Ok(cell);
        }
        let V::Object(key) = key else {
            return Err("WeakMap key identity".into());
        };
        let cell = self
            .heap
            .reference_for(&value)
            .map_err(|_| "WeakMap reference capacity")?;
        self.object_maps
            .get_mut(&owner)
            .ok_or("missing WeakMap")?
            .set(key, V::Reference(cell))?;
        Ok(cell)
    }

    pub(super) fn write_weak_map_dimensions(
        &mut self,
        frame: &mut Frame,
        map: ObjectId,
        dimensions: &Tokens,
        rhs: V,
    ) -> R<()> {
        let (entry, rest) = dimensions.split_first().ok_or("WeakMap dimension")?;
        let key = self.map_write_offset(frame, &V::Object(map), entry.body())?;
        let original = self.call_object_map(map, "WeakMap", "offsetGet", &[key.share()])?;
        let cell = match original { V::Reference(cell) => Some(cell), _ => None };
        let mut root = self.dynamic_return(original)?;
        if let V::Bytes(bytes) = root {
            let (updated, _) = self.write_string_dimension(frame, bytes, rest, rhs)?;
            if let Some(bytes) = updated {
                self.write_weak_map_payload(map, key, cell, V::Bytes(bytes))?;
            }
            return Ok(());
        }
        let mut keys = Vec::new();
        let mut append = false;
        for (index, dimension) in rest.iter().enumerate() {
            if dimension.body().is_empty() {
                if index + 1 != rest.len() {
                    return Err("nested append before final offset".into());
                }
                append = true;
                break;
            }
            let offset = self.eval(frame, dimension.body())?;
            keys.push(self.array_key(frame, &offset)?);
        }
        if matches!(rhs, V::Undefined) {
            super::super::array_path::unset_array_value(&mut root, &keys)
                .map_err(|error| format!("WeakMap dimension unset {error:?}"))?;
        } else {
            let last = if append { None } else { keys.pop() };
            if !matches!(rhs, V::Reference(_)) {
                if let Some(leaf) = aliases::leaf(&self.heap, &root, &keys, last.as_ref()) {
                    return self.assign_tracked_reference(leaf, &rhs);
                }
            }
            super::super::set_array_value(&mut root, &keys, last, rhs, self.mode)
                .map_err(|error| format!("WeakMap dimension assignment {error:?}"))?;
        }
        self.write_weak_map_payload(map, key, cell, root)
    }

    fn write_weak_map_payload(
        &mut self, map: ObjectId, key: V, cell: Option<crate::ReferenceId>, value: V,
    ) -> R<()> {
        if let Some(cell) = cell {
            return self.assign_tracked_reference(cell, &value);
        }
        self.call_object_map(map, "WeakMap", "offsetSet", &[key, value]).map(|_| ())
    }

    pub(super) fn object_map_cursor(
        &mut self,
        owner: ObjectId,
        by_reference: bool,
    ) -> R<generators::Cursor> {
        let value = V::Object(owner);
        let weak = self.object_class(&value)?.eq_ignore_ascii_case("WeakMap");
        if by_reference && !weak {
            return self.raise_error("An iterator cannot be used with foreach by reference".into());
        }
        Ok(generators::Cursor::Map(Cursor {
            owner: value,
            order: None,
            by_reference,
            weak,
            index: 0,
        }))
    }

    pub(super) fn pull_object_map(&mut self, cursor: &mut Cursor) -> R<Option<(V, V)>> {
        let V::Object(owner) = cursor.owner else {
            return Err("object map iterator owner".into());
        };
        let store = self
            .object_maps
            .get_mut(&owner)
            .ok_or("missing object map")?;
        let Some((order, id, value)) = store.after(cursor.order) else {
            return Ok(None);
        };
        cursor.order = Some(order);
        if cursor.weak {
            let value = if cursor.by_reference && !matches!(value, V::Reference(_)) {
                let cell = self
                    .heap
                    .reference_for(value)
                    .map_err(|_| "WeakMap value reference")?;
                let value = V::Reference(cell);
                store.set(id, value.share())?;
                value
            } else {
                value.share()
            };
            return Ok(Some((V::Object(id), value)));
        }
        let index = cursor.index;
        cursor.index = index.checked_add(1).ok_or("object map iteration limit")?;
        Ok(Some((V::Int(index), V::Object(id))))
    }
}
