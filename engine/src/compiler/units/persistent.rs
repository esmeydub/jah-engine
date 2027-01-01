//! Worker-local LRU. Only the immutable token tree and its syntax plans
//! survive a request. Keys compare every source byte, including comments.
use super::{Code, Prepared, Spelling};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

const LIMIT: usize = 32 * 1024 * 1024;
const COUNT: usize = 768;

#[derive(Default, Clone)]
pub(crate) struct Shared(Rc<RefCell<Cache>>);
struct Entry {
    unit: Prepared,
    weight: usize,
    stamp: u64,
}
#[derive(Default)]
struct Cache {
    entries: HashMap<Rc<String>, Entry>,
    used: usize,
    clock: u64,
    hits: u64,
    misses: u64,
    evictions: u64,
    skipped: u64,
}

// Charge shared spans once through the key. Include per-allocation
// allowances. This is a retention budget, not a process RSS estimate.
fn charge(code: &Code) -> usize {
    let mut size = std::mem::size_of_val(&**code) + 48;
    for token in &**code {
        size += match &token.spelling {
            Spelling::Round(c) | Spelling::Square(c) | Spelling::Attribute(c) | Spelling::Brace(c) | Spelling::Variable(c) => charge(c),
            Spelling::Text(s) => s.len() + 48,
            Spelling::Binary(b) => b.len() + 48,
            _ => 0,
        };
    }
    size
}

impl Cache {
    fn insert(&mut self, key: Rc<String>, unit: Prepared, count: usize, limit: usize) {
        let weight = key.capacity() + 128 + charge(&unit.code) + std::mem::size_of_val(&*unit.line_starts);
        if weight > limit || self.entries.try_reserve(1).is_err() {
            self.skipped += 1;
            return;
        }
        while self.entries.len() >= count || self.used > limit - weight {
            let victim = self
                .entries
                .iter()
                .min_by_key(|(_, e)| e.stamp)
                .map(|(k, _)| k.clone());
            let Some(victim) = victim else { return };
            if let Some(e) = self.entries.remove(&victim) {
                self.used -= e.weight;
                self.evictions += 1;
            }
        }
        let stamp = self.clock;
        if let Some(prev) = self.entries.insert(
            key,
            Entry {
                unit,
                weight,
                stamp,
            },
        ) {
            self.used -= prev.weight;
        }
        self.used += weight;
    }
}
impl Shared {
    pub(crate) fn stats(&self) -> String {
        let c = self.0.borrow();
        format!(
            "entries={} bytes={} hits={} misses={} evictions={} skipped={}",
            c.entries.len(),
            c.used,
            c.hits,
            c.misses,
            c.evictions,
            c.skipped
        )
    }
    pub(super) fn find(&self, key: &String) -> Option<Prepared> {
        let mut c = self.0.borrow_mut();
        c.clock = c.clock.saturating_add(1);
        let stamp = c.clock;
        if let Some(e) = c.entries.get_mut(key) {
            e.stamp = stamp;
            let unit = e.unit.clone();
            c.hits += 1;
            Some(unit)
        } else {
            c.misses += 1;
            None
        }
    }
    pub(super) fn insert(&self, key: Rc<String>, unit: Prepared) {
        self.0.borrow_mut().insert(key, unit, COUNT, LIMIT)
    }
}

#[cfg(test)]
mod tests {
    use super::super::Units;
    use super::*;
    fn put(c: &Shared, src: &str, limit: usize) {
        let key = Rc::new(src.to_owned());
        assert!(c.find(&key).is_none());
        let unit = super::super::prepare(key.as_bytes(), Some(&key)).unwrap();
        c.0.borrow_mut().insert(key, unit, 2, limit);
    }
    #[test]
    fn lru_live_tree() {
        let c = Shared::default();
        let a = "<?php echo 1;";
        let b = "<?php echo 2;";
        put(&c, a, LIMIT);
        put(&c, b, LIMIT);
        let live = c.find(&b.into()).unwrap();
        assert!(c.find(&a.into()).is_some());
        put(&c, "<?php echo 3;", LIMIT);
        assert!(c.find(&b.into()).is_none());
        assert!(c.find(&a.into()).is_some());
        assert_eq!(c.0.borrow().evictions, 1);
        assert!(!live.code.is_empty());
    }
    #[test]
    fn byte_budget() {
        let c = Shared::default();
        put(&c, "<?php echo ('abc');", LIMIT);
        let n = c.0.borrow().used;
        put(&c, "<?php echo ('xyz');", n);
        put(&c, "<?php echo ('uvw');", n - 1);
        let state = c.0.borrow();
        assert_eq!(
            (
                state.used,
                state.entries.len(),
                state.skipped,
                state.evictions
            ),
            (n, 1, 1, 1)
        );
    }
    #[test]
    fn uncached_inputs() {
        let c = Shared::default();
        let mut u = Units {
            shared: Some(c.clone()),
            ..Default::default()
        };
        assert!(u.prepare(b"<?php (".to_vec()).is_err());
        let _ = u.prepare(b"<?php //\xff".to_vec());
        let mut big = Vec::with_capacity(131073);
        big.extend_from_slice(b"<?php echo 1;");
        u.prepare(big).unwrap();
        assert!(c.0.borrow().entries.is_empty());
    }
    #[test]
    fn reuse_across_requests() {
        let c = Shared::default();
        let read = || {
            Units {
                shared: Some(c.clone()),
                ..Default::default()
            }
            .prepare(b"<?php echo 42;".to_vec())
            .unwrap()
        };
        let first = read();
        let second = read();
        assert!(Rc::ptr_eq(&first.code, &second.code));
        assert_eq!(c.0.borrow().hits, 1);
    }
}
