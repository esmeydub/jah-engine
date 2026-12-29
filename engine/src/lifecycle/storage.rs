//! Slot ownership, generation validation and reusable display handles.
use super::{Heap, HeapError, Id, Node, NonZeroUsize, ObjectId, Slot};
impl Heap {
    pub fn live_slots(&self) -> usize {
        self.slots.len() - self.free.len()
    }
    pub(crate) fn slot_span(&self) -> usize {
        self.slots.len()
    }
    pub(super) fn insert(&mut self, node: Node) -> Result<Id, HeapError> {
        let reused = self.free.last().copied();
        let i = reused.unwrap_or(self.slots.len());
        if reused.is_none() {
            if i >= self.limits.slots {
                return Err(HeapError::Limit);
            }
            self.slots
                .try_reserve(1)
                .map_err(|_| HeapError::Allocation)?;
            // Keep enough capacity to retire all allocated slots without allocating.
            if self.free.capacity() <= i {
                self.free
                    .try_reserve(i + 1 - self.free.len())
                    .map_err(|_| HeapError::Allocation)?;
            }
        }
        let id = Id::new(i)?;
        let display_handle = if node.is_object() {
            Some(self.allocate_display_handle()?)
        } else {
            None
        };
        let slot = Slot {
            id,
            node: Some(node),
            display_handle,
        };
        if reused.is_some() {
            self.free.pop();
            self.slots[i] = slot;
        } else {
            self.slots.push(slot);
        }
        Ok(id)
    }
    fn allocate_display_handle(&mut self) -> Result<NonZeroUsize, HeapError> {
        if let Some(handle) = self.free_display_handles.pop() {
            return Ok(handle);
        }
        let handle = NonZeroUsize::new(self.next_display_handle).ok_or(HeapError::Limit)?;
        let next = self
            .next_display_handle
            .checked_add(1)
            .ok_or(HeapError::Limit)?;
        // Reserve the return path before publishing a new handle.
        self.free_display_handles
            .try_reserve(handle.get())
            .map_err(|_| HeapError::Allocation)?;
        self.next_display_handle = next;
        Ok(handle)
    }
    pub(crate) fn object_display_handle(&self, object: ObjectId) -> Result<usize, HeapError> {
        let slot = self
            .slots
            .get(object.0.index())
            .filter(|slot| slot.id == object.0 && slot.node.is_some())
            .ok_or(HeapError::Stale)?;
        slot.display_handle
            .map(NonZeroUsize::get)
            .ok_or(HeapError::WrongKind)
    }
    pub(super) fn node(&self, id: Id) -> Result<&Node, HeapError> {
        self.slots
            .get(id.index())
            .filter(|s| s.id == id)
            .and_then(|s| s.node.as_ref())
            .ok_or(HeapError::Stale)
    }
    pub(super) fn node_mut(&mut self, id: Id) -> Result<&mut Node, HeapError> {
        self.slots
            .get_mut(id.index())
            .filter(|s| s.id == id)
            .and_then(|s| s.node.as_mut())
            .ok_or(HeapError::Stale)
    }
    pub(super) fn retire(&mut self, i: usize) {
        let slot = &mut self.slots[i];
        if let Some(handle) = slot.display_handle.take() {
            self.free_display_handles.push(handle);
        }
        slot.node = None;
        self.free.push(i);
    }
}
