//! Identity graph with registered roots and temporary borrowed VM roots.
//! External IDs are non-owning tokens; explicit collection and finalization protocol.
use crate::{ByteString, PhpArray, Value};
use crate::execution::exceptions::{ImplicitThrowable, ThrowableClass};
use crate::execution::trace::Trace;
use std::{collections::HashMap, num::NonZeroUsize};

mod reference_topology;
mod registered_cow;
pub use registered_cow::RegisteredCowError;
pub(crate) mod direct_links;
mod table_ownership;
mod table_links;
#[cfg(test)]
mod array_contract_tests;
pub(crate) use table_ownership::TableElementLink;
pub use table_links::TableLinkError;
pub use direct_links::DirectReferenceLinks;
use direct_links::ReferenceCell;
pub use reference_topology::{ReferenceLinks, ReferenceTopology, ReferenceCopyAction, ReferenceCopyPreview};

mod identity;
mod contracts;
use identity::Id;
pub use identity::{ObjectId,ReferenceId,RootId,WeakObjectId};
pub use contracts::{HeapLimits,HeapError,Collection,CollectionStep};
mod storage;
mod references;
mod properties;
mod direct_property;
mod collection;
mod cycle_scan;
mod cycle_count;
#[derive(Debug)]
enum ThrowableKind {
    Explicit(ThrowableClass),
    Implicit(ImplicitThrowable),
}

#[derive(Debug)]
pub(crate) struct Throwable {
    kind: ThrowableKind,
    pub(crate) code: i64,
    previous: Option<ObjectId>,
    message: Option<ByteString>,
}

impl Throwable {
    pub(crate) fn class(&self) -> ThrowableClass {
        match self.kind {
            ThrowableKind::Explicit(class) => class,
            ThrowableKind::Implicit(fault) => fault.class(),
        }
    }

    pub(crate) fn previous(&self) -> Value { self.previous.map_or(Value::Null, Value::Object) }

    pub(crate) fn raw_message(&self) -> &[u8] {
        match self.kind {
            ThrowableKind::Implicit(fault) => fault.message(),
            ThrowableKind::Explicit(_) => self.message.as_ref().map_or(b"", ByteString::as_bytes),
        }
    }

    pub(crate) fn message(&self, limit: usize) -> Result<ByteString, crate::DataError> {
        let bytes = match self.kind {
            ThrowableKind::Implicit(fault) => fault.message(),
            ThrowableKind::Explicit(_) => match &self.message {
                Some(bytes) if bytes.limit() == limit => return Ok(bytes.share()),
                Some(bytes) => bytes.as_bytes(),
                None => b"",
            },
        };
        ByteString::from_bytes(bytes, limit)
    }
}

#[derive(Debug)]
enum Node {
    Root(Value),
    Object { class: u16, fields: Vec<(ByteString, Value)>, unset_declared: u64 },
    Closure { scope:Option<Option<usize>>, function: usize, captures: Vec<(usize, Value)> },
    Throwable(Throwable),
    Reference(ReferenceCell),
}

impl Node {
    fn is_object(&self) -> bool { matches!(self, Self::Object { .. } | Self::Closure { .. } | Self::Throwable(_)) }
}

#[derive(Debug)]
struct Slot { id: Id, node: Option<Node>, display_handle: Option<NonZeroUsize> }
/// Bounds are logical: slots (including roots), fields per object, and values
/// visited per validation/collection. No implicit GC or native callbacks.
#[derive(Debug)]
pub struct Heap {
    slots: Vec<Slot>, free: Vec<usize>, limits: HeapLimits,
    traces: HashMap<ObjectId, Trace>,
    finalizers: HashMap<ObjectId, bool>, pending: Option<ObjectId>,
    direct_property_links: usize,
    next_display_handle: usize,
    free_display_handles: Vec<NonZeroUsize>,
    class_work: std::cell::Cell<usize>,
}
impl Heap {
    pub fn new(limit: usize, field_limit: usize, work_limit: usize) -> Self {
        Self::with_limits(HeapLimits { slots: limit, fields: field_limit, work: work_limit })
    }
    pub fn limits(&self) -> HeapLimits { self.limits }
    pub fn with_limits(limits: HeapLimits) -> Self {
        Self { slots: Vec::new(), free: Vec::new(), limits, traces: HashMap::new(),
            finalizers: HashMap::new(), pending: None, direct_property_links: 0, next_display_handle: 1, free_display_handles: Vec::new(), class_work: std::cell::Cell::new(crate::execution::CLASS_WORK) }
    }
    pub fn object(&mut self) -> Result<ObjectId, HeapError> {
        self.insert(Node::Object { class: 0, fields: Vec::new(), unset_declared: 0 }).map(ObjectId)
    }
    /// Closure environments live in the identity graph. Borrowed captures
    /// cannot outlive a frame; each stored value is an owned/shared snapshot.
    pub(crate) fn create_closure(
        &mut self, function: usize, captures: Vec<(usize, Value)>,
    ) -> Result<ObjectId, HeapError> {
        if captures.len() > crate::execution::MAX_ARGS { return Err(HeapError::Limit); }
        for (index, (slot, value)) in captures.iter().enumerate() {
            if captures[..index].iter().any(|(previous, _)| previous == slot) {
                return Err(HeapError::WrongKind);
            }
            self.validate(value)?;
        }
        self.insert(Node::Closure { scope:None,function, captures }).map(ObjectId)
    }
    pub(crate) fn closure_scope(&self,id:ObjectId)->Result<Option<Option<usize>>,HeapError>{
        match self.node(id.0)?{Node::Closure{scope,..}=>Ok(*scope),_=>Err(HeapError::WrongKind)}
    }
    pub(crate) fn rebind_closure(&mut self,function:usize, captures:Vec<(usize,Value)>,scope:Option<usize>)->Result<ObjectId,HeapError>{
        let id=self.create_closure(function,captures)?;
        let Node::Closure{scope:target,..}=self.node_mut(id.0)? else{return Err(HeapError::WrongKind)};
        *target=Some(scope);
        Ok(id)
    }
    pub(crate) fn closure_function(&self, id: ObjectId) -> Result<Option<usize>, HeapError> {
        match self.node(id.0)? {
            Node::Closure { function, .. } => Ok(Some(*function)),
            node if node.is_object() => Ok(None),
            _ => Err(HeapError::WrongKind),
        }
    }
    pub(crate) fn closure_captures(&self, id: ObjectId) -> Result<Option<&[(usize, Value)]>, HeapError> {
        match self.node(id.0)? {
            Node::Closure { captures, .. } => Ok(Some(captures)),
            node if node.is_object() => Ok(None),
            _ => Err(HeapError::WrongKind),
        }
    }
    // Closure captures are initialized at construction and never overwritten
    // by a returning frame. Reference captures write through their heap cells.
    /// Only VM-validated module descriptors create a nonzero class tag.
    pub(crate) fn class_object(&mut self, class: u16, defaults: &[(ByteString,Value)]) -> Result<ObjectId, HeapError> {
        self.class_object_with_metadata(class, defaults, false, false)
    }
    pub(crate) fn class_object_with_metadata(
        &mut self, class: u16, defaults: &[(ByteString, Value)], linked_fields: bool, segmented: bool,
    ) -> Result<ObjectId, HeapError> {
        if class==0 || usize::from(class)>crate::execution::MAX_CLASSES || defaults.len()>self.limits.fields {return Err(HeapError::Limit);}
        let mut fields=Vec::new();
        fields.try_reserve_exact(defaults.len()).map_err(|_|HeapError::Allocation)?;
        for (k,v) in defaults {
            let value = match v {
                Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::Bytes(_) => v.share(),
                Value::Undefined if linked_fields => Value::Undefined,
                Value::Array(array) if linked_fields && !array.has_identity_edges() => {
                    if segmented { Self::segmented_default(v)? } else { v.share() }
                }
                _ => return Err(HeapError::WrongKind),
            };
            fields.push((k.share(), value));
        }
        self.insert(Node::Object {class,fields,unset_declared:0}).map(ObjectId)
    }
    // Class metadata has already charged the entire tree. Rebuild the
    // literal using the request's array representation before publishing it.
    fn segmented_default(value: &Value) -> Result<Value, HeapError> {
        let Value::Array(template) = value else {
            return Ok(value.share());
        };
        let mut array = PhpArray::new_segmented(crate::execution::ARRAY_ENTRIES);
        for index in 0..template.len() {
            let (key, item) = template.entry(index).ok_or(HeapError::WrongKind)?;
            array.set(key, Self::segmented_default(item)?).map_err(|_| HeapError::Allocation)?;
        }
        Ok(Value::Array(array))
    }
    pub(crate) fn new_throwable(
        &mut self, class: ThrowableClass, message: Option<ByteString>, code: i64, previous: Option<ObjectId>,
    ) -> Result<ObjectId, HeapError> {
        if let Some(id) = previous {
            self.throwable(id)?.ok_or(HeapError::WrongKind)?;
        }
        self.insert(Node::Throwable(Throwable { kind: ThrowableKind::Explicit(class), code, previous, message })).map(ObjectId)
    }

    pub(crate) fn implicit_throwable(&mut self, fault: ImplicitThrowable) -> Result<ObjectId, HeapError> {
        self.insert(Node::Throwable(Throwable {
            kind: ThrowableKind::Implicit(fault), code: 0, previous: None, message: None,
        })).map(ObjectId)
    }

    pub(crate) fn throwable(&self, id: ObjectId) -> Result<Option<&Throwable>, HeapError> {
        match self.node(id.0)? {
            Node::Throwable(data) => Ok(Some(data)),
            Node::Object { .. } | Node::Closure { .. } => Ok(None),
            _ => Err(HeapError::WrongKind),
        }
    }

    /// Merge disjoint causes. A shared tail means the lists already
    /// intersect, so appending the older head would introduce a cycle.
    pub(crate) fn chain_throwables(
        &mut self, current: ObjectId, older: ObjectId, work: &mut usize,
    ) -> Result<(), HeapError> {
        if current == older { return Ok(()); }
        let tail = |mut id, work: &mut usize| {
            loop {
                *work = work.checked_sub(1).ok_or(HeapError::WorkLimit)?;
                let data = self.throwable(id)?.ok_or(HeapError::WrongKind)?;
                match data.previous {
                    Some(next) => id = next,
                    None => return Ok(id),
                }
            }
        };
        let current_tail = tail(current, work)?;
        let older_tail = tail(older, work)?;
        if current_tail != older_tail {
            let Node::Throwable(data) = self.node_mut(current_tail.0)? else { return Err(HeapError::WrongKind); };
            data.previous = Some(older);
        }
        Ok(())
    }

    pub(crate) fn set_throwable_trace(&mut self, id: ObjectId, trace: Trace) -> Result<(), HeapError> {
        self.throwable(id)?.ok_or(HeapError::WrongKind)?;
        self.traces.try_reserve(1).map_err(|_| HeapError::Allocation)?;
        self.traces.insert(id, trace);
        Ok(())
    }

    pub(crate) fn throwable_trace(&self, id: ObjectId) -> Option<&Trace> {
        self.traces.get(&id)
    }

    pub(crate) fn object_class(&self,object:ObjectId)->Result<u16,HeapError>{
        match self.node(object.0)? {
            Node::Object { class, .. } => Ok(*class),
            Node::Closure { .. } => Ok(u16::MAX),
            Node::Throwable(data) => Ok(data.class().class_tag()),
            _ => Err(HeapError::WrongKind),
        }
    }
    pub(crate) fn charge_class_work(&self,n:usize)->Result<(),HeapError>{
        self.class_work.set(self.class_work.get().checked_sub(n).ok_or(HeapError::WorkLimit)?);Ok(())
    }
    // Bound the entire linear name search; no charge for the historical stdClass path.
    fn class_lookup_fields(&self,class:u16,len:usize,name:&[u8])->Result<(),HeapError>{
        if class==0{return Ok(());}
        let unit=1usize.checked_add(name.len().max(crate::execution::MAX_CLASS_NAME)).ok_or(HeapError::WorkLimit)?;
        let n=len.checked_mul(unit).and_then(|n|n.checked_add(1)).ok_or(HeapError::WorkLimit)?;
        self.charge_class_work(n)
    }
    fn class_lookup(&self,object:ObjectId,name:&[u8])->Result<(),HeapError>{
        match self.node(object.0)? {
            Node::Object{class,fields,..}=>self.class_lookup_fields(*class,fields.len(),name),
            Node::Throwable(_) => Ok(()),
            _=>Err(HeapError::WrongKind),
        }
    }
    pub fn is_live(&self, id: ObjectId) -> bool { self.node(id.0).is_ok_and(Node::is_object) }
    /// Obtain a weak identity without changing reachability.
    pub fn downgrade(&self, id: ObjectId) -> Result<WeakObjectId, HeapError> {
        if self.node(id.0)?.is_object() { Ok(WeakObjectId(id)) } else { Err(HeapError::WrongKind) }
    }
    pub fn weak_is_live(&self, weak: WeakObjectId) -> bool { self.is_live(weak.0) }
    /// Upgrade atomically into a registered strong root, or return None for a dead/foreign identity.
    pub fn upgrade_weak(&mut self, weak: WeakObjectId) -> Result<Option<RootId>, HeapError> {
        if !self.weak_is_live(weak) { return Ok(None); }
        self.root(&Value::Object(weak.0)).map(Some)
    }
    /// Register once, before finalization. Entries are bounded by live object count.
    pub fn register_finalizer(&mut self, object: ObjectId) -> Result<(), HeapError> {
        if !self.node(object.0)?.is_object() { return Err(HeapError::WrongKind); }
        if self.finalizers.contains_key(&object) { return Err(HeapError::FinalizerState); }
        self.finalizers.try_reserve(1).map_err(|_| HeapError::Allocation)?;
        let _ = self.finalizers.insert(object, false);
        Ok(())
    }
    /// Complete the externally dispatched finalizer. A later collection re-traces all roots.
    /// The executor must call this once even if the user finalizer reports an exception.
    pub fn finish_finalizer(&mut self, object: ObjectId) -> Result<(), HeapError> {
        if self.pending != Some(object) { return Err(HeapError::FinalizerState); }
        let state = self.finalizers.get_mut(&object).ok_or(HeapError::FinalizerState)?;
        if *state { return Err(HeapError::FinalizerState); }
        *state = true;
        self.pending = None;
        Ok(())
    }
}
#[cfg(test)]
mod borrowed_root_tests;
#[cfg(test)]
mod user_class_heap_tests;
#[cfg(test)]
mod closure_environment_tests;
#[cfg(test)]
mod contract_tests;
