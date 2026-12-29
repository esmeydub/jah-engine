//! Token minting is private to the heap. Display handles are unrelated.
use super::HeapError;
use std::num::NonZeroU64;
use std::sync::atomic::{AtomicU32, Ordering};
// Unique process-wide serials prevent cross-heap confusion and stale-slot reuse.
// Exhaustion is an error, never wrap. Not an allocation or operation counter.
static SERIAL: AtomicU32 = AtomicU32::new(1);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Id(NonZeroU64);
impl Id {
    pub(super) fn new(index: usize) -> Result<Self, HeapError> {
        let index = u32::try_from(index).map_err(|_| HeapError::Limit)?;
        let mut serial = SERIAL.load(Ordering::Relaxed);
        loop {
            let next = serial.checked_add(1).ok_or(HeapError::Limit)?;
            match SERIAL.compare_exchange_weak(serial, next, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => break,
                Err(observed) => serial = observed,
            }
        }
        // The serial starts at one and stops before wrapping. Carry
        // that invariant in the ID so optional links need only one word.
        NonZeroU64::new((u64::from(serial) << 32) | u64::from(index))
            .map(Self)
            .ok_or(HeapError::Limit)
    }
    pub(super) fn index(self) -> usize {
        (self.0.get() & u64::from(u32::MAX)) as usize
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ObjectId(pub(super) Id);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReferenceId(pub(super) Id);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RootId(pub(super) Id);
/// Non-owning identity; does not register a strong root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WeakObjectId(pub(super) ObjectId);
