//! Contiguous, exclusively owned temporary slots. Not a PHP array or hash table.
use crate::{Value, DataError};
use crate::memory::{reserve, checked_end};

#[derive(Debug)]
pub struct PackedValues { values: Vec<Value>, limit: usize }
impl PackedValues {
    pub fn new(limit: usize) -> Self { Self { values: Vec::new(), limit } }
    pub fn with_capacity(capacity: usize, limit: usize) -> Result<Self, DataError> {
        checked_end(0, capacity, limit)?;
        let mut values = Vec::new();
        values.try_reserve_exact(capacity).map_err(|_| DataError::AllocationFailed)?;
        Ok(Self { values, limit })
    }
    /// Prepare initialized VM slots in a single reserved buffer.
    pub(crate) fn undefined_slots(count: usize) -> Result<Self, DataError> {
        let mut slots = Self::with_capacity(count, count)?;
        slots.values.resize_with(count, || Value::Undefined);
        Ok(slots)
    }
    #[inline]
    pub fn len(&self) -> usize { self.values.len() }
    #[inline]
    pub fn is_empty(&self) -> bool { self.values.is_empty() }
    #[inline]
    pub fn capacity(&self) -> usize { self.values.capacity() }
    #[inline]
    pub fn as_slice(&self) -> &[Value] { &self.values }
    #[inline]
    pub fn get(&self, index: usize) -> Option<&Value> { self.values.get(index) }
    #[inline]
    pub fn get_mut(&mut self, index: usize) -> Option<&mut Value> { self.values.get_mut(index) }
    /// On failure return the original value to its owner.
    #[inline]
    pub fn push(&mut self, value: Value) -> Result<(), (DataError, Value)> {
        let len = self.values.len();
        // Logical limit must be checked even if the allocator over-reserved.
        if len >= self.limit { return Err((DataError::LimitExceeded, value)); }
        if len == self.values.capacity() {
            if let Err(error) = self.grow_for_push() { return Err((error, value)); }
        }
        self.values.push(value);
        Ok(())
    }
    #[cold]
    #[inline(never)]
    fn grow_for_push(&mut self) -> Result<(), DataError> {
        reserve(&mut self.values, 1, self.limit)
    }
    pub fn replace(&mut self, index: usize, value: Value) -> Result<Value, (DataError, Value)> {
        match self.values.get_mut(index) {
            Some(slot) => Ok(std::mem::replace(slot, value)),
            None => Err((DataError::OutOfBounds, value)),
        }
    }
    pub fn pop(&mut self) -> Option<Value> { self.values.pop() }
    pub fn clear(&mut self) { self.values.clear(); }
}

/// Explicit homogeneous integer temporaries. Not a PHP array; the compiler must
/// establish eligibility or use general slots. No implicit coercion or narrowing.
#[derive(Debug)]
pub struct IntegerValues { values: Vec<i64>, limit: usize }
impl IntegerValues {
    pub fn new(limit: usize) -> Self { Self { values: Vec::new(), limit } }
    pub fn with_capacity(capacity: usize, limit: usize) -> Result<Self, DataError> {
        checked_end(0, capacity, limit)?;
        let mut values = Vec::new();
        values.try_reserve_exact(capacity).map_err(|_| DataError::AllocationFailed)?;
        Ok(Self { values, limit })
    }
    pub fn len(&self) -> usize { self.values.len() }
    pub fn is_empty(&self) -> bool { self.values.is_empty() }
    pub fn capacity(&self) -> usize { self.values.capacity() }
    pub fn as_slice(&self) -> &[i64] { &self.values }
    #[inline]
    pub fn push(&mut self, value: i64) -> Result<(), DataError> {
        if self.values.len() >= self.limit { return Err(DataError::LimitExceeded); }
        if self.values.len() == self.values.capacity() { reserve(&mut self.values, 1, self.limit)?; }
        self.values.push(value); Ok(())
    }
    pub fn replace(&mut self, index: usize, value: i64) -> Result<i64, DataError> {
        self.values.get_mut(index).map(|slot| std::mem::replace(slot, value)).ok_or(DataError::OutOfBounds)
    }
    pub fn pop(&mut self) -> Option<i64> { self.values.pop() }
    pub fn clear(&mut self) { self.values.clear(); }
    /// Widen to general values before any non-integer operation. On reservation
    /// failure return the original owner unchanged. No information is discarded.
    pub fn try_into_general(self) -> Result<PackedValues, (DataError, Self)> {
        let mut values = Vec::new();
        if values.try_reserve_exact(self.values.len()).is_err() { return Err((DataError::AllocationFailed, self)); }
        let limit = self.limit;
        values.extend(self.values.into_iter().map(Value::Int));
        Ok(PackedValues { values, limit })
    }
}

/// Execution-local cache of one *empty* register allocation. Not a value cache.
/// The VM must release direct bindings before returning a frame to this owner.
/// The retained capacity (not merely its length) is bounded independently of
/// the active frame budget. No live values or identities may enter the cache.
const RETAINED_FRAME_SLOTS: usize = 1024;
#[derive(Default)]
pub(crate) struct FrameStorage { empty: Option<PackedValues>, spare: Option<PackedValues> }
impl FrameStorage {
    pub(crate) fn acquire(&mut self, count: usize) -> Result<PackedValues, DataError> {
        // Use the smallest suitable buffer, preserving the larger one for nested calls.
        let candidate = if self.spare.as_ref().is_some_and(|s| s.capacity() >= count) {
            &mut self.spare
        } else { &mut self.empty };
        if candidate.as_ref().is_some_and(|s| s.capacity() >= count) {
            let mut slots = candidate.take().expect("eligible empty frame");
            debug_assert!(slots.is_empty());
            slots.limit = count;
            // Capacity was established above; initialize every logical slot.
            slots.values.resize_with(count, || Value::Undefined);
            Ok(slots)
        } else {
            PackedValues::undefined_slots(count)
        }
    }
    pub(crate) fn recycle(&mut self, mut slots: PackedValues) {
        let cap = slots.capacity();
        if cap == 0 || cap > RETAINED_FRAME_SLOTS { return; }
        // Drop all payloads and table ownership before retaining the allocation.
        slots.clear();
        slots.limit = 0;
        if self.empty.as_ref().is_none_or(|s| s.capacity()<cap) {
            let Some(old)=self.empty.replace(slots) else {
                if self.spare.as_ref().is_some_and(|s| s.capacity()+cap>RETAINED_FRAME_SLOTS){self.spare=None;}
                return;
            };
            slots=old;
        }
        let room=RETAINED_FRAME_SLOTS-self.empty.as_ref().unwrap().capacity();
        if self.spare.as_ref().is_some_and(|s|s.capacity()>room){self.spare=None;}
        if slots.capacity()<=room && self.spare.as_ref().is_none_or(|s|s.capacity()<slots.capacity()){
            self.spare=Some(slots);
        }
    }
}

#[cfg(test)]
mod frame_storage_tests {
    use super::*;
    #[test]
    fn allocation_reused_with_fresh_values_and_exact_limit() {
        let mut storage = FrameStorage::default();
        let mut slots = storage.acquire(8).unwrap();
        let address = slots.as_slice().as_ptr();
        slots.replace(0, Value::Int(99)).unwrap();
        storage.recycle(slots);
        assert!(storage.empty.as_ref().unwrap().is_empty());
        let mut next = storage.acquire(3).unwrap();
        assert_eq!(address, next.as_slice().as_ptr());
        assert!(next.as_slice().iter().all(|v| matches!(v, Value::Undefined)));
        assert!(matches!(next.push(Value::Int(1)), Err((DataError::LimitExceeded, _))));
        storage.recycle(next);
        let full = storage.acquire(8).unwrap();
        assert_eq!(full.len(), 8);
        assert_eq!(address, full.as_slice().as_ptr());
    }
    #[test]
    fn no_reuse_of_active_frame_or_oversized_buffer() {
        let mut storage = FrameStorage::default();
        let first = storage.acquire(4).unwrap();
        let second = storage.acquire(4).unwrap();
        assert_ne!(first.as_slice().as_ptr(), second.as_slice().as_ptr());
        storage.recycle(first);
        storage.recycle(second);
        let cap = storage.empty.as_ref().unwrap().capacity();
        let big = storage.acquire(RETAINED_FRAME_SLOTS + 1).unwrap();
        storage.recycle(big);
        assert_eq!(storage.empty.as_ref().unwrap().capacity(), cap);
    }
    #[test]
    fn reuse_does_not_retain_string_owners() {
        let mut storage = FrameStorage::default();
        let mut bytes = crate::ByteString::from_bytes(b"abc", 8).unwrap();
        let mut slots = storage.acquire(1).unwrap();
        slots.replace(0, Value::Bytes(bytes.share())).unwrap();
        let address = bytes.as_bytes().as_ptr();
        storage.recycle(slots);
        bytes.set_byte(0, b'z').unwrap();
        assert_eq!(address, bytes.as_bytes().as_ptr());
        assert_eq!(bytes.as_bytes(), b"zbc");
    }
    #[test]
    fn repeated_reuse_has_one_allocation_for_same_shape() {
        let mut storage = FrameStorage::default();
        let first = storage.acquire(16).unwrap();
        let address = first.as_slice().as_ptr();
        storage.recycle(first);
        for _ in 0..4096 {
            let mut frame = storage.acquire(16).unwrap();
            assert_eq!(address, frame.as_slice().as_ptr());
            assert!(frame.as_slice().iter().all(|v| matches!(v, Value::Undefined)));
            frame.replace(15, Value::Int(1)).unwrap();
            storage.recycle(frame);
        }
    }
}
