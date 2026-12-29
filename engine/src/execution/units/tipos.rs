//! Request-local prediction for repeated hierarchy queries. Only the result of
//! a complete, side-effect-free walk may train a slot. A collision is a miss.
use super::tuning::{self, Tuning};
use std::cell::{Cell, RefCell};
use std::hash::{DefaultHasher, Hash, Hasher};

const SLOTS: usize = 64;
const MAX_KEY_BYTES: usize = 256;

#[derive(Default)]
struct Entry {
    key: String,
    split: usize,
    classes: usize,
    result: bool,
}

pub(super) struct TypePredictor {
    slots: RefCell<[Entry; SLOTS]>,
    #[cfg(any(test, feature = "transformer-lab"))]
    sampled_type: bool,
    hits: Cell<usize>,
    misses: Cell<usize>,
}

impl Default for TypePredictor {
    fn default() -> Self {
        Self {
            slots: RefCell::new(std::array::from_fn(|_| Entry::default())),
            #[cfg(any(test, feature = "transformer-lab"))]
            sampled_type: Tuning::selected().sampled_type,
            hits: Cell::new(0),
            misses: Cell::new(0),
        }
    }
}

impl TypePredictor {
    pub(super) fn counts(&self) -> (usize, usize) {
        (self.hits.get(), self.misses.get())
    }

    // Declarations only append to the request's class table. Parents and
    // interfaces are fixed before publication. Recheck aliases in the caller
    // on every access and invalidate even negative results on a declaration.
    pub(super) fn resolve(
        &self,
        classes: usize,
        class: &str,
        target: &str,
        walk: impl FnOnce() -> bool,
    ) -> bool {
        let len = class.len().saturating_add(target.len());
        if len == 0 || len > MAX_KEY_BYTES {
            self.misses.set(self.misses.get() + 1);
            return walk();
        }
        #[cfg(any(test, feature = "transformer-lab"))]
        let sampled_type = self.sampled_type;
        #[cfg(not(any(test, feature = "transformer-lab")))]
        let sampled_type = Tuning::selected().sampled_type;
        let index = route(class, target, sampled_type);
        {
            let slots = self.slots.borrow();
            let slot = &slots[index];
            if slot.classes == classes
                && slot.split == class.len()
                && slot.key.len() == len
                && slot.key.starts_with(class)
                && slot.key.ends_with(target)
            {
                self.hits.set(self.hits.get() + 1);
                return slot.result;
            }
        }

        self.misses.set(self.misses.get() + 1);
        let result = walk();
        let mut slots = self.slots.borrow_mut();
        let slot = &mut slots[index];
        slot.key.clear();
        if slot.key.try_reserve_exact(len).is_ok() {
            slot.key.push_str(class);
            slot.key.push_str(target);
            slot.split = class.len();
            slot.classes = classes;
            slot.result = result;
        }
        result
    }
}

// Identity and class-table generation are still checked by resolve().
fn route(class: &str, target: &str, sampled: bool) -> usize {
    if sampled {
        let key = tuning::sample(class) ^ tuning::sample(target).rotate_left(11);
        return (key.wrapping_mul(0x9e37_79b9) >> (32 - SLOTS.trailing_zeros())) as usize;
    }
    let mut hash = DefaultHasher::new();
    (class, target).hash(&mut hash);
    hash.finish() as usize % SLOTS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn predictor(sampled: bool) -> TypePredictor {
        TypePredictor {
            sampled_type: sampled,
            ..TypePredictor::default()
        }
    }

    #[test]
    fn collision_never_authorizes_other_pair() {
        for sampled in [false, true] {
            let p = predictor(sampled);
            let target = "Interface";
            let mut indices: [Option<String>; SLOTS] = std::array::from_fn(|_| None);
            let (first, other) = (0..=SLOTS)
                .map(|i| format!("Class{i}"))
                .find_map(|name| {
                    let slot = route(&name, target, sampled);
                    if let Some(previous) = indices[slot].take() {
                        Some((previous, name))
                    } else {
                        indices[slot] = Some(name);
                        None
                    }
                })
                .expect("65 distinct names must collide in 64 slots");
            assert!(p.resolve(4, &first, target, || true));
            assert!(!p.resolve(4, &other, target, || false));
            assert!(!p.resolve(4, &other, target, || panic!("cached exact false")));
            assert!(p.resolve(4, &first, target, || true));
            assert_eq!(p.counts(), (1, 3));
        }
    }

    #[test]
    fn class_count_and_delimiter_invalidate() {
        for sampled in [false, true] {
            let p = predictor(sampled);
            assert!(!p.resolve(2, "AB", "C", || false));
            assert!(!p.resolve(2, "AB", "C", || panic!()));
            assert!(p.resolve(2, "A", "BC", || true));
            assert!(p.resolve(3, "AB", "C", || true));
            assert!(p.resolve(3, "AB", "C", || panic!()));
            assert_eq!(p.counts(), (2, 3));
        }
    }

    #[test]
    fn bounded_keys_and_utf8_are_exact() {
        for sampled in [false, true] {
            let p = predictor(sampled);
            let oversized = "x".repeat(257);
            assert!(p.resolve(1, &oversized, "", || true));
            assert!(!p.resolve(1, &oversized, "", || false));
            assert!(p.resolve(1, "", "", || true));
            assert!(!p.resolve(1, "", "", || false));
            assert!(p.resolve(3, "", "例", || true));
            assert!(p.resolve(3, "", "例", || panic!()));
            assert!(!p.resolve(3, "例", "", || false));
            assert_eq!(p.counts(), (1, 6));
        }
    }

    #[test]
    fn reentrant_walk_releases_borrow() {
        for sampled in [false, true] {
            let p = predictor(sampled);
            assert!(p.resolve(2, "Outer", "Target", || {
                !p.resolve(2, "Inner", "Target", || false)
            }));
            assert!(p.resolve(2, "Outer", "Target", || panic!()));
        }
    }
}
