//! One anchor per heap cell, one counted token per registered table entry.
use super::ReferenceId;
use crate::DataError;
use std::rc::Rc;

#[derive(Debug, Default)]
pub(super) struct TableAnchor(Rc<()>);
impl TableAnchor {
    pub(super) fn count(&self) -> usize {
        Rc::strong_count(&self.0) - 1
    }
    pub(super) fn acquire(&self, id: ReferenceId) -> Result<TableElementLink, DataError> {
        TableElementLink::acquire(id, &self.0)
    }
}

// A dedicated Rc allocation has exactly one anchor in the heap and one
// strong owner per registered element. There are no public Clone operations.
// The limit includes the anchor; keep well below Rc's overflow boundary.
const OWNER_LIMIT: usize = if usize::BITS > 32 {
    u32::MAX as usize
} else {
    isize::MAX as usize
};
#[derive(Debug)]
pub(crate) struct TableElementLink {
    id: ReferenceId,
    owner: Rc<()>,
}
impl TableElementLink {
    fn acquire(id: ReferenceId, owner: &Rc<()>) -> Result<Self, DataError> {
        if Rc::strong_count(owner) >= OWNER_LIMIT {
            return Err(DataError::LimitExceeded);
        }
        Ok(Self {
            id,
            owner: Rc::clone(owner),
        })
    }
    pub(crate) fn id(&self) -> ReferenceId {
        self.id
    }
    pub(crate) fn try_duplicate(&self) -> Result<Self, DataError> {
        Self::acquire(self.id, &self.owner)
    }
}
