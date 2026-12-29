//! Logical heap budgets and externally observable collection outcomes.
use super::ObjectId;
/// Maximum live slots (including roots), fields per object and work per traversal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeapLimits {
    pub slots: usize,
    pub fields: usize,
    pub work: usize,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeapError {
    Limit,
    Allocation,
    Stale,
    WrongKind,
    WorkLimit,
    FinalizationRequired,
    FinalizerPending,
    FinalizerState,
}
/// `visited_values` includes additional bounded direct-binding release work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Collection {
    pub objects: usize,
    pub references: usize,
    pub visited_values: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectionStep {
    Finalize(ObjectId),
    Complete(Collection),
}
