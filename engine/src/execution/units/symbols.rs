//! Request symbols retain their insertion position alongside their owned value.
use super::*;

const LINEAR_LIMIT: usize = 6;
type Slot = (V, usize);

enum Storage {
    Linear(Vec<(String, Slot)>),
    Hashed(Map<String, Slot>),
}

impl Default for Storage {
    fn default() -> Self {
        Self::Linear(Vec::new())
    }
}

#[derive(Default)]
pub(super) struct Symbols {
    storage: Storage,
    sequence: usize,
}

impl Symbols {
    pub(super) fn with_capacity(capacity: usize) -> Self {
        let storage = if capacity > LINEAR_LIMIT {
            Storage::Hashed(Map::with_capacity(capacity))
        } else {
            Storage::Linear(Vec::with_capacity(capacity))
        };
        Self { storage, sequence: 0 }
    }

    pub(super) fn insert(&mut self, name: String, value: V) {
        if let Storage::Linear(entries) = &mut self.storage {
            if let Some((_, slot)) = entries.iter_mut().find(|(key, _)| key == &name) {
                replace(slot, value, &mut self.sequence);
                return;
            }
            if entries.len() < LINEAR_LIMIT {
                self.sequence += 1;
                entries.push((name, (value, self.sequence)));
                return;
            }
            let mut promoted = Map::with_capacity(LINEAR_LIMIT + 1);
            promoted.extend(std::mem::take(entries));
            self.storage = Storage::Hashed(promoted);
        }
        let Storage::Hashed(entries) = &mut self.storage else { unreachable!() };
        use std::collections::hash_map::Entry;
        match entries.entry(name) {
            Entry::Occupied(mut entry) => replace(entry.get_mut(), value, &mut self.sequence),
            Entry::Vacant(entry) => {
                self.sequence += 1;
                entry.insert((value, self.sequence));
            }
        }
    }

    pub(super) fn contains_key(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    pub(super) fn get(&self, name: &str) -> Option<&V> {
        let slot = match &self.storage {
            Storage::Linear(entries) => entries.iter().find(|(key, _)| key == name).map(|(_, slot)| slot),
            Storage::Hashed(entries) => entries.get(name),
        }?;
        Some(&slot.0)
    }

    pub(super) fn get_mut(&mut self, name: &str) -> Option<&mut V> {
        let slot = match &mut self.storage {
            Storage::Linear(entries) => entries.iter_mut().find(|(key, _)| key == name).map(|(_, slot)| slot),
            Storage::Hashed(entries) => entries.get_mut(name),
        }?;
        Some(&mut slot.0)
    }

    pub(super) fn snapshot(&self, name: &str) -> V {
        self.get(name).map_or(V::Null, V::share)
    }

    pub(super) fn values(&self) -> impl Iterator<Item = &V> {
        self.iter().map(|(_, value)| value)
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = (&String, &V)> {
        self.entries().map(|(name, (value, _))| (name, value))
    }

    pub(super) fn ordered(&self) -> Vec<(&str, &V)> {
        let mut defined: Vec<_> = self.entries()
            .filter(|(_, (value, _))| !matches!(value, V::Undefined))
            .collect();
        defined.sort_unstable_by_key(|(_, (_, sequence))| *sequence);
        defined.into_iter().map(|(name, (value, _))| (name.as_str(), value)).collect()
    }

    fn entries(&self) -> impl Iterator<Item = (&String, &Slot)> {
        let (linear, hashed) = match &self.storage {
            Storage::Linear(entries) => (Some(entries), None),
            Storage::Hashed(entries) => (None, Some(entries)),
        };
        linear.into_iter().flat_map(|entries| entries.iter().map(|(name, slot)| (name, slot)))
            .chain(hashed.into_iter().flat_map(Map::iter))
    }
}

fn replace(slot: &mut Slot, value: V, sequence: &mut usize) {
    if matches!(slot.0, V::Undefined) && !matches!(value, V::Undefined) {
        *sequence += 1;
        slot.1 = *sequence;
    }
    slot.0 = value;
}
