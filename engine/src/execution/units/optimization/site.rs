//! Bounded evidence for a call offset and exact method spelling.
//! Keys remain on the engine side of the Transformer boundary.
pub(super) const SITES: usize = 4;
pub(super) const STEP: usize = 32;

pub(super) struct Evidence {
    pub(super) offset: u32,
    method: String,
    pub(super) misses: usize,
    pub(super) skipped: usize,
    next: usize,
}

impl Evidence {
    pub(super) fn new(offset: u32, method: &str) -> Option<Self> {
        let mut key = String::new();
        key.try_reserve_exact(method.len()).ok()?;
        key.push_str(method);
        Some(Self {
            offset,
            method: key,
            misses: 0,
            skipped: 0,
            next: STEP,
        })
    }

    pub(super) fn matches(&self, offset: u32, method: &str) -> bool {
        self.offset == offset && self.method == method
    }

    pub(super) fn record(&mut self, skipped: bool) -> bool {
        self.misses = self.misses.saturating_add(1);
        if skipped {
            self.skipped = self.skipped.saturating_add(1);
        }
        if self.skipped < self.next {
            return false;
        }
        self.next = self.next.saturating_add(STEP);
        true
    }
}
