//! Request-local prediction for repeated hierarchy queries. Only the result of
//! a complete, side-effect-free walk may train a slot. A collision is a miss.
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
    hits: Cell<usize>,
    misses: Cell<usize>,
}

impl Default for TypePredictor {
    fn default() -> Self {
        Self {
            slots: RefCell::new(std::array::from_fn(|_| Entry::default())),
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
        let mut hash = DefaultHasher::new();
        (class, target).hash(&mut hash);
        let index = hash.finish() as usize % SLOTS;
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
