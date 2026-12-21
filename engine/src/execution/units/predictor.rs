//! A bounded two-way inline cache for request-local user methods.
//! A byte offset selects a bucket, never a target. Unrelated sites and files
//! may collide, so every use verifies the full class and method spelling.
//! Only immutable positive declarations are retained, never the receiver.
use super::{Function, Rc};

const BUCKETS: usize = 256;
const MAX_KEY: usize = 256;

pub(super) struct Target {
    pub class: String,
    method: String,
    pub fun: Rc<Function>,
}

#[derive(Default)]
struct Bucket {
    ways: [Option<Rc<Target>>; 2],
    replacements: u8,
    pause: u8,
}

#[derive(Default)]
pub(super) struct Methods {
    entries: Vec<Bucket>,
    pub skipped: usize,
    pub hits: usize,
    pub misses: usize,
}

impl Methods {
    fn bucket(site: u32, method: &str) -> usize {
        // Spread aligned offsets and unrelated files without hashing the entire key.
        let salt = u32::from(method.as_bytes().first().copied().unwrap_or(0));
        let key = site ^ (method.len() as u32).rotate_left(12) ^ salt.rotate_left(20);
        (key.wrapping_mul(0x9e37_79b9) >> (32 - BUCKETS.trailing_zeros())) as usize
    }

    pub(super) fn probe(&mut self, site: u32, class: &str, method: &str) -> Option<Rc<Target>> {
        if let Some(bucket) = self.entries.get_mut(Self::bucket(site, method)) {
            for way in 0..2 {
                if let Some(target) = &bucket.ways[way] {
                    if target.class == class && target.method == method {
                        self.hits += 1;
                        bucket.replacements = 0;
                        let result = target.clone();
                        if way != 0 {
                            bucket.ways.swap(0, way);
                        }
                        return Some(result);
                    }
                }
            }
        }
        self.misses += 1;
        None
    }

    pub(super) fn train(&mut self, site: u32, class: &str, method: &str, fun: &Rc<Function>) {
        if class.len().saturating_add(method.len()) > MAX_KEY || !fun.captures.is_empty() {
            return;
        }
        if self.entries.is_empty() {
            if self.entries.try_reserve_exact(BUCKETS).is_err() {
                return;
            }
            self.entries.resize_with(BUCKETS, Default::default);
        }
        let bucket = &mut self.entries[Self::bucket(site, method)];
        // Arguments can recurse and install exactly the target we missed.
        if bucket
            .ways
            .iter()
            .flatten()
            .any(|t| t.class == class && t.method == method)
        {
            return;
        }
        if bucket.ways[1].is_some() {
            // Keep looking up the two survivors. Only pause allocations.
            // A new dominant class can always enter after eight misses.
            if bucket.pause != 0 {
                bucket.pause -= 1;
                self.skipped += 1;
                return;
            }
            bucket.replacements += 1;
            if bucket.replacements == 4 {
                bucket.replacements = 0;
                bucket.pause = 8;
            }
        }
        bucket.ways[1] = bucket.ways[0].take();
        bucket.ways[0] = Some(Rc::new(Target {
            class: class.into(),
            method: method.into(),
            fun: fun.clone(),
        }));
    }
}
