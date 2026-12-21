//! Identity graph with registered roots and temporary borrowed VM roots.
//! External IDs are non-owning tokens; explicit collection and finalization protocol.
use crate::{ByteString, PhpArray, Value};
use crate::execution::exceptions::{ImplicitThrowable, ThrowableClass};
use crate::execution::trace::Trace;
use std::{collections::HashMap, num::{NonZeroU64, NonZeroUsize}};
use std::sync::atomic::{AtomicU32, Ordering};

mod reference_topology;
mod registered_cow;
pub use registered_cow::RegisteredCowError;
pub(crate) mod direct_links;
pub(crate) mod table_links;
pub use table_links::TableLinkError;
pub use direct_links::DirectReferenceLinks;
use direct_links::{binding, BindingKind, ReferenceCell};
pub use reference_topology::{ReferenceLinks, ReferenceTopology, ReferenceCopyAction, ReferenceCopyPreview};

// Unique process-wide serials prevent cross-heap confusion and stale-slot reuse.
// Exhaustion is an error, never wrap. Not an allocation or operation counter.
static SERIAL: AtomicU32 = AtomicU32::new(1);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Id(NonZeroU64);
impl Id {
    fn new(index: usize) -> Result<Self, HeapError> {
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
            .map(Self).ok_or(HeapError::Limit)
    }
    fn index(self) -> usize { (self.0.get() & u64::from(u32::MAX)) as usize }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ObjectId(Id);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReferenceId(Id);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RootId(Id);
/// Non-owning identity; does not register a strong root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WeakObjectId(ObjectId);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeapError { Limit, Allocation, Stale, WrongKind, WorkLimit, FinalizationRequired, FinalizerPending, FinalizerState }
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
/// `visited_values` includes additional bounded direct-binding release work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Collection { pub objects: usize, pub references: usize, pub visited_values: usize }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectionStep { Finalize(ObjectId), Complete(Collection) }

/// Bounds are logical: slots (including roots), fields per object, and values
/// visited per validation/collection. No implicit GC or native callbacks.
#[derive(Debug)]
pub struct Heap {
    slots: Vec<Slot>, free: Vec<usize>, limit: usize, field_limit: usize, work_limit: usize,
    traces: HashMap<ObjectId, Trace>,
    finalizers: HashMap<ObjectId, bool>, pending: Option<ObjectId>,
    direct_property_links: usize,
    next_display_handle: usize,
    free_display_handles: Vec<NonZeroUsize>,
    class_work: std::cell::Cell<usize>,
}
impl Heap {
    pub fn new(limit: usize, field_limit: usize, work_limit: usize) -> Self {
        Self { slots: Vec::new(), free: Vec::new(), limit, field_limit, work_limit, traces: HashMap::new(),
            finalizers: HashMap::new(), pending: None, direct_property_links: 0, next_display_handle: 1, free_display_handles: Vec::new(), class_work: std::cell::Cell::new(crate::execution::CLASS_WORK) }
    }
    pub fn live_slots(&self) -> usize { self.slots.len() - self.free.len() }
    pub(crate) fn slot_span(&self) -> usize { self.slots.len() }
    fn insert(&mut self, node: Node) -> Result<Id, HeapError> {
        let reused = self.free.last().copied();
        let i = reused.unwrap_or(self.slots.len());
        if reused.is_none() {
            if i >= self.limit { return Err(HeapError::Limit); }
            self.slots.try_reserve(1).map_err(|_| HeapError::Allocation)?;
            // Keep enough capacity to retire all allocated slots without allocating.
            if self.free.capacity() <= i {
                self.free.try_reserve(i + 1 - self.free.len()).map_err(|_| HeapError::Allocation)?;
            }
        }
        let id = Id::new(i)?;
        let display_handle = if node.is_object() { Some(self.allocate_display_handle()?) } else { None };
        let slot = Slot { id, node: Some(node), display_handle };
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
        let next = self.next_display_handle.checked_add(1).ok_or(HeapError::Limit)?;
        // Reserve the return path before publishing a new handle.
        self.free_display_handles.try_reserve(handle.get()).map_err(|_| HeapError::Allocation)?;
        self.next_display_handle = next;
        Ok(handle)
    }
    pub(crate) fn object_display_handle(&self, object: ObjectId) -> Result<usize, HeapError> {
        let slot = self.slots.get(object.0.index())
            .filter(|slot| slot.id == object.0 && slot.node.is_some()).ok_or(HeapError::Stale)?;
        slot.display_handle.map(NonZeroUsize::get).ok_or(HeapError::WrongKind)
    }
    fn node(&self, id: Id) -> Result<&Node, HeapError> {
        self.slots.get(id.index()).filter(|s| s.id == id)
            .and_then(|s| s.node.as_ref()).ok_or(HeapError::Stale)
    }
    fn node_mut(&mut self, id: Id) -> Result<&mut Node, HeapError> {
        self.slots.get_mut(id.index()).filter(|s| s.id == id)
            .and_then(|s| s.node.as_mut()).ok_or(HeapError::Stale)
    }
    fn retire(&mut self, i: usize) {
        let slot = &mut self.slots[i];
        if let Some(handle) = slot.display_handle.take() {
            self.free_display_handles.push(handle);
        }
        slot.node = None;
        self.free.push(i);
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
        if class==0 || usize::from(class)>crate::execution::MAX_CLASSES || defaults.len()>self.field_limit {return Err(HeapError::Limit);}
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
    pub fn root(&mut self, value: &Value) -> Result<RootId, HeapError> {
        self.validate(value)?;
        let reference = binding(value);
        self.transition_direct_link(BindingKind::Root, None, reference)?;
        match self.insert(Node::Root(value.share())) {
            Ok(id) => Ok(RootId(id)),
            Err(error) => {
                self.transition_direct_link(BindingKind::Root, reference, None)?;
                Err(error)
            }
        }
    }
    pub fn raw_root(&self, root: RootId) -> Result<&Value, HeapError> {
        match self.node(root.0)? { Node::Root(v) => Ok(v), _ => Err(HeapError::WrongKind) }
    }
    fn raw_root_mut(&mut self, root: RootId) -> Result<&mut Value, HeapError> {
        match self.node_mut(root.0)? { Node::Root(v) => Ok(v), _ => Err(HeapError::WrongKind) }
    }
    pub fn remove_root(&mut self, root: RootId) -> Result<(), HeapError> {
        let reference = binding(self.raw_root(root)?);
        self.transition_direct_link(BindingKind::Root, reference, None)?;
        self.retire(root.0.index());
        Ok(())
    }
    pub fn dereference<'a>(&'a self, value: &'a Value) -> Result<&'a Value, HeapError> {
        match value {
            Value::Reference(r) => match self.node(r.0)? {
                Node::Reference(cell) => Ok(&cell.payload), _ => Err(HeapError::WrongKind),
            },
            _ => Ok(value),
        }
    }
    pub fn read_root(&self, root: RootId) -> Result<&Value, HeapError> {
        self.dereference(self.raw_root(root)?)
    }
    fn checked_assignment(&self, value: &Value) -> Result<Value, HeapError> {
        let v = self.dereference(value)?;
        self.validate(v)?;
        Ok(v.share())
    }
    fn write_cell(&mut self, id: ReferenceId, value: Value) -> Result<(), HeapError> {
        match self.node_mut(id.0)? {
            Node::Reference(cell) => { cell.payload = value; Ok(()) }, _ => Err(HeapError::WrongKind),
        }
    }
    /// PHP assignment to a variable: write through an existing alias; do not create one.
    pub fn assign_root(&mut self, root: RootId, value: &Value) -> Result<(), HeapError> {
        let next = self.checked_assignment(value)?;
        let target = match self.raw_root(root)? { Value::Reference(r) => Some(*r), _ => None };
        if let Some(id) = target { self.write_cell(id, next) }
        else { *self.raw_root_mut(root)? = next; Ok(()) }
    }
    /// VM-owned slots use the same identity cells as registered heap roots.
    /// The VM supplies borrowed roots at allocation-pressure safepoints.
    pub(crate) fn reference_for(&mut self, value: &Value) -> Result<ReferenceId, HeapError> {
        if let Value::Reference(id) = value {
            self.dereference(value)?;
            return Ok(*id);
        }
        let payload = if matches!(value, Value::Undefined) { Value::Null } else { self.checked_assignment(value)? };
        self.insert(Node::Reference(ReferenceCell::new(payload))).map(ReferenceId)
    }
    pub(crate) fn assign_reference(&mut self, id: ReferenceId, value: &Value) -> Result<(), HeapError> {
        let next = self.checked_assignment(value)?;
        self.write_cell(id, next)
    }
    // Closed flat VM domain only. Its verifier establishes that the array
    // contains scalar values / registered scalar cells, never a root cell.
    // Sharing a table handle here is not a logical table duplication.
    pub(crate) fn reference_flat_vm_table(&mut self, table:&PhpArray)->Result<ReferenceId,HeapError>{
        self.insert(Node::Reference(ReferenceCell::new(Value::Array(table.share())))).map(ReferenceId)
    }
    // In the closed domain all table cells have direct owners only. Once the
    // last direct binding disappears the acyclic payload must drop now, not
    // at a later GC: retaining it would keep semantic table links alive.
    // No arbitrary external handles, registered roots or properties exist in
    // this execution domain. Do not use this for the general identity heap.
    pub(crate) fn release_flat_vm_table_if_unbound(&mut self,id:ReferenceId)->Result<(),HeapError>{
        if !matches!(self.node(id.0)?,Node::Reference(cell) if matches!(&cell.payload,Value::Array(_))){return Ok(());}
        if self.direct_reference_links(id)?.total()==0 {
            // Closure environments own edges, not register direct links.
            // Keep an array cell until the mark/sweep collector can decide
            // whether the capturing Closure itself remains reachable.
            let mut work = 0usize;
            for slot in &self.slots {
                work = work.checked_add(1).filter(|n| *n <= self.work_limit)
                    .ok_or(HeapError::WorkLimit)?;
                if let Some(Node::Closure { captures, .. }) = &slot.node {
                    work = work.checked_add(captures.len()).filter(|n| *n <= self.work_limit)
                        .ok_or(HeapError::WorkLimit)?;
                    if captures.iter().any(|(_, value)| matches!(value, Value::Reference(link) if *link == id)) {
                        return Ok(());
                    }
                }
            }
            if self.tracked_table_element_links(id)?!=0{return Err(HeapError::WrongKind);}
            self.retire(id.0.index());
        }
        Ok(())
    }
    /// VM-only mutable access to a checked cell. The VM inserts only validated, execution-local values.
    pub(crate) fn reference_value_mut(&mut self, id: ReferenceId) -> Result<&mut Value, HeapError> {
        match self.node_mut(id.0)? { Node::Reference(cell) => Ok(&mut cell.payload), _ => Err(HeapError::WrongKind) }
    }
    /// Bind two existing variable slots to the same reference cell (not a reference chain).
    pub fn bind_alias(&mut self, target: RootId, source: RootId) -> Result<(), HeapError> {
        let old_target = binding(self.raw_root(target)?);
        let old_source = binding(self.raw_root(source)?);
        if target == source { return Ok(()); }
        let raw = self.raw_root(source)?.share();
        let id = self.reference_for(&raw)?;
        self.transition_direct_link(BindingKind::Root, old_source, Some(id))?;
        if let Err(error) = self.transition_direct_link(BindingKind::Root, old_target, Some(id)) {
            self.transition_direct_link(BindingKind::Root, Some(id), old_source)?;
            return Err(error);
        }
        *self.raw_root_mut(source)? = Value::Reference(id);
        *self.raw_root_mut(target)? = Value::Reference(id);
        Ok(())
    }
    /// Borrow ordered fields for bounded semantic comparison; never expose mutable storage.
    pub(crate) fn comparison_fields(&self, object: ObjectId) -> Result<(u16,&[(ByteString, Value)]), HeapError> {
        match self.node(object.0)? {
            Node::Object { class, fields, .. } => Ok((*class,fields.as_slice())),
            Node::Throwable(data) => Ok((data.class().class_tag(), &[])),
            _ => Err(HeapError::WrongKind),
        }
    }
    pub fn property(&self, object: ObjectId, name: &[u8]) -> Result<Option<&Value>, HeapError> {
        self.property_at(object, name, None)
    }
    // Only the VM can supply a checked slot. Dynamic objects and public API
    // callers retain name lookup. Never fall back to a different owner's slot.
    fn field_position(fields: &[(ByteString, Value)], name: &[u8], slot: Option<u8>) -> Result<Option<usize>, HeapError> {
        if let Some(slot) = slot {
            let index = usize::from(slot);
            return fields.get(index).filter(|(key,_)| key.as_bytes() == name)
                .map(|_| Some(index)).ok_or(HeapError::WrongKind);
        }
        Ok(fields.iter().position(|(key, _)| key.as_bytes() == name))
    }
    pub(crate) fn property_at(&self, object: ObjectId, name: &[u8], slot: Option<u8>) -> Result<Option<&Value>, HeapError> {
        match self.node(object.0)? {
            Node::Object {class,fields,..} => {
                self.class_lookup_fields(*class,fields.len(),name)?;
                Self::field_position(fields, name, slot)?.map(|i| self.dereference(&fields[i].1)).transpose()
            },
            Node::Throwable(_) => Ok(None),
            _ => Err(HeapError::WrongKind),
        }
    }
    /// VM-only access, including write-through to the existing reference cell.
    /// The caller may publish only validated execution-local values, as for reference_value_mut.
    pub(crate) fn property_value_mut(&mut self, object: ObjectId, name: &[u8], slot: Option<u8>) -> Result<Option<&mut Value>, HeapError> {
        self.class_lookup(object,name)?;
        let (pos, reference)=match self.node(object.0)? {
            Node::Object { fields, .. } => match Self::field_position(fields, name, slot)? {
                Some(pos) => (pos, binding(&fields[pos].1)),
                None => return Ok(None),
            },
            _ => return Err(HeapError::WrongKind),
        };
        if let Some(id)=reference {return self.reference_value_mut(id).map(Some);}
        match self.node_mut(object.0)? {
            Node::Object { fields, .. } => Ok(fields.get_mut(pos).map(|(_,v)|v)),
            _ => Err(HeapError::WrongKind),
        }
    }
    pub(crate) fn shallow_clone(&mut self, object:ObjectId)->Result<ObjectId,HeapError>{
        if let Node::Closure{function,scope,captures}=self.node(object.0)?{
            self.charge_class_work(captures.len()+1)?;
            let mut copy=Vec::new();
            copy.try_reserve_exact(captures.len()).map_err(|_|HeapError::Allocation)?;
            for (slot,value) in captures{copy.push((*slot,value.share()));}
            return self.insert(Node::Closure{function:*function,scope:*scope,captures:copy}).map(ObjectId);
        }
        let Node::Object{class,fields,unset_declared}=self.node(object.0)? else{return Err(HeapError::WrongKind)};
        self.charge_class_work(fields.len()+1)?;
        let mut copy=Vec::new();
        copy.try_reserve_exact(fields.len()).map_err(|_|HeapError::Allocation)?;
        for (key,value) in fields {
            // Shared reference cells need link accounting on insertion.
            if matches!(value,Value::Reference(_)){return Err(HeapError::WrongKind);}
            copy.push((key.share(),value.share()));
        }
        self.insert(Node::Object{class:*class,fields:copy,unset_declared:*unset_declared}).map(ObjectId)
    }
    /// Dynamic binary property names; no class hooks or typed property rules yet.
    pub fn set_property(&mut self, object: ObjectId, name: &ByteString, value: &Value) -> Result<(), HeapError> {
        self.set_property_permitted(object,name,value,false,None)
    }
    pub(crate) fn set_property_permitted(&mut self, object:ObjectId,name:&ByteString,value:&Value,dynamic:bool,slot:Option<u8>)->Result<(),HeapError>{
        self.class_lookup(object,name.as_bytes())?;
        let next = self.checked_assignment(value)?;
        let field_limit = self.field_limit;
        match self.node_mut(object.0)? {
            Node::Object { class, fields, unset_declared } => {
                if let Some(i) = Self::field_position(fields, name.as_bytes(), slot)? {
                    let v = &mut fields[i].1;
                    if let Some(bit)=1u64.checked_shl(i as u32) { *unset_declared &= !bit; }
                    if let Value::Reference(id) = v { let id = *id; return self.write_cell(id, next); }
                    *v = next; return Ok(());
                }
                if *class!=0 && !dynamic {return Err(HeapError::WrongKind);}
                if fields.len() >= field_limit { return Err(HeapError::Limit); }
                fields.try_reserve(1).map_err(|_| HeapError::Allocation)?;
                fields.push((name.share(),next)); Ok(())
            }
            _ => Err(HeapError::WrongKind),
        }
    }
    /// Bind a property to a checked reference cell, replacing (not writing through) its old binding.
    pub(crate) fn bind_property(&mut self, object: ObjectId, name: &ByteString, id: ReferenceId) -> Result<(), HeapError> {
        self.bind_property_at(object, name, id, None)
    }
    pub(crate) fn bind_property_at(&mut self, object: ObjectId, name: &ByteString, id: ReferenceId, slot: Option<u8>) -> Result<(), HeapError> {
        self.class_lookup(object,name.as_bytes())?;
        self.direct_reference_links(id)?;
        let limit = self.field_limit;
        let (position, old) = match self.node_mut(object.0)? {
            Node::Object { class, fields, .. } => {
                if let Some(i) = Self::field_position(fields, name.as_bytes(), slot)? {
                    (Some(i), binding(&fields[i].1))
                } else {
                    if *class!=0 {return Err(HeapError::WrongKind);}
                    if fields.len() >= limit { return Err(HeapError::Limit); }
                    fields.try_reserve(1).map_err(|_| HeapError::Allocation)?;
                    (None, None)
                }
            }
            _ => return Err(HeapError::WrongKind),
        };
        self.transition_direct_link(BindingKind::Property, old, Some(id))?;
        match self.node_mut(object.0)? {
            Node::Object { fields, .. } => {
                if let Some(i) = position { fields[i].1 = Value::Reference(id); }
                else { fields.push((name.share(), Value::Reference(id))); }
                Ok(())
            }
            _ => Err(HeapError::WrongKind),
        }
    }
    /// Create or reuse a reference to a simple property. Missing stdClass properties start at null.
    #[cfg(test)]
    pub(crate) fn reference_property(&mut self, object: ObjectId, name: &ByteString) -> Result<ReferenceId, HeapError> {
        self.reference_property_at(object, name, None)
    }
    pub(crate) fn reference_property_at(&mut self, object: ObjectId, name: &ByteString, slot: Option<u8>) -> Result<ReferenceId, HeapError> {
        self.class_lookup(object,name.as_bytes())?;
        let limit = self.field_limit;
        let raw = match self.node_mut(object.0)? {
            Node::Object { class, fields, .. } => match Self::field_position(fields, name.as_bytes(), slot)? {
                Some(i) => fields[i].1.share(),
                None => {
                    if *class!=0 {return Err(HeapError::WrongKind);}
                    if fields.len() >= limit { return Err(HeapError::Limit); }
                    fields.try_reserve(1).map_err(|_| HeapError::Allocation)?;
                    Value::Null
                }
            },
            _ => return Err(HeapError::WrongKind),
        };
        let id = self.reference_for(&raw)?;
        self.bind_property_at(object, name, id, slot)?;
        Ok(id)
    }
    // Keep the declared layout and distinguish unset typed fields from fields
    // that have never been initialized. Only the former can invoke __get.
    pub(crate) fn explicitly_unset(&self, object: ObjectId, name: &[u8],slot:Option<u8>) -> Result<bool, HeapError> {
        match self.node(object.0)? {
            Node::Object { class, fields, unset_declared } => {
                if *unset_declared == 0 { return Ok(false); }
                self.class_lookup_fields(*class,fields.len(),name)?;
                Ok(Self::field_position(fields, name, slot)?.is_some_and(|i|
                    1u64.checked_shl(i as u32).is_some_and(|bit| unset_declared & bit != 0)))
            }
            _ => Ok(false),
        }
    }
    pub(crate) fn unset_declared(&mut self, object: ObjectId, name: &[u8], slot: Option<u8>) -> Result<(), HeapError> {
        self.class_lookup(object,name)?;
        let (index, old) = match self.node(object.0)? {
            Node::Object { fields, .. } => Self::field_position(fields, name, slot)?
                .map(|i| (i,binding(&fields[i].1))).ok_or(HeapError::WrongKind)?,
            _ => return Err(HeapError::WrongKind),
        };
        let bit=1u64.checked_shl(index as u32).ok_or(HeapError::Limit)?;
        self.transition_direct_link(BindingKind::Property, old, None)?;
        match self.node_mut(object.0)? {
            Node::Object { fields,unset_declared,.. } => {
                fields[index].1=Value::Undefined;
                *unset_declared |= bit;
                Ok(())
            }
            _ => Err(HeapError::WrongKind),
        }
    }
    pub(crate) fn unset_property(&mut self, object: ObjectId, name: &[u8]) -> Result<(), HeapError> {
        if self.object_class(object)?!=0{return Err(HeapError::WrongKind);}
        let (position, old) = match self.node(object.0)? {
            Node::Object { fields, .. } => match fields.iter().enumerate().find(|(_, (k, _))| k.as_bytes() == name) {
                Some((i, (_, value))) => (i, binding(value)),
                None => return Ok(()),
            },
            _ => return Err(HeapError::WrongKind),
        };
        self.transition_direct_link(BindingKind::Property, old, None)?;
        match self.node_mut(object.0)? {
            Node::Object { fields, .. } => { fields.remove(position); Ok(()) },
            _ => Err(HeapError::WrongKind),
        }
    }
    fn push<'a>(&self, stack: &mut Vec<&'a Value>, value: &'a Value, visited: usize) -> Result<(), HeapError> {
        if stack.len() >= self.work_limit.saturating_sub(visited) { return Err(HeapError::WorkLimit); }
        stack.try_reserve(1).map_err(|_| HeapError::Allocation)?;
        stack.push(value); Ok(())
    }
    fn typed_node(&self, v: &Value) -> Result<Option<(Id, &Node)>, HeapError> {
        match v {
            Value::Object(r) => match self.node(r.0)? { node if node.is_object() => Ok(Some((r.0,node))), _ => Err(HeapError::WrongKind) },
            Value::Reference(r) => match self.node(r.0)? { n @ Node::Reference(_) => Ok(Some((r.0,n))), _ => Err(HeapError::WrongKind) },
            _ => Ok(None),
        }
    }
    /// Validate direct and nested handle tokens before publishing a value.
    fn validate(&self, value: &Value) -> Result<(), HeapError> {
        if self.work_limit == 0 { return Err(HeapError::WorkLimit); }
        if !matches!(value, Value::Array(_)) { self.typed_node(value)?; return Ok(()); }
        let mut stack = Vec::new(); let mut visited = 0;
        self.push(&mut stack,value,visited)?;
        while let Some(v) = stack.pop() {
            visited += 1;
            self.typed_node(v)?;
            if let Value::Array(a) = v {
                    if !a.has_identity_edges() { continue; }
                for i in 0..a.len() { self.push(&mut stack,a.value_at(i).expect("array invariant"),visited)?; }
            }
        }
        Ok(())
    }
    fn trace(&self, external: &[&Value]) -> Result<(Vec<bool>, usize), HeapError> {
        let mut marked = Vec::new();
        marked.try_reserve_exact(self.slots.len()).map_err(|_| HeapError::Allocation)?;
        marked.resize(self.slots.len(),false);
        let mut visited = 0;
        {
            let mut stack = Vec::new();
            for (i,slot) in self.slots.iter().enumerate() {
                if let Some(Node::Root(v)) = &slot.node {
                    marked[i] = true;
                    self.push(&mut stack,v,visited)?;
                }
            }
            for &v in external { self.push(&mut stack,v,visited)?; }
            while let Some(v) = stack.pop() {
                visited += 1;
                if let Value::Array(a) = v {
                    if !a.has_identity_edges() { continue; }
                    for i in 0..a.len() { self.push(&mut stack,a.value_at(i).expect("array invariant"),visited)?; }
                }
                if let Some((id,node)) = self.typed_node(v)? {
                    if marked[id.index()] { continue; }
                    marked[id.index()] = true;
                    match node {
                        Node::Object { fields, .. } => for (_,v) in fields { self.push(&mut stack,v,visited)?; },
                        Node::Closure { captures, .. } => for (_, v) in captures { self.push(&mut stack, v, visited)?; },
                        Node::Throwable(data) => {
                            self.trace_throwable_causes(data.previous, &mut marked, &mut visited, stack.len())?;
                        },
                        Node::Reference(cell) => self.push(&mut stack,&cell.payload,visited)?,
                        Node::Root(_) => return Err(HeapError::WrongKind),
                    }
                }
            }
        }
        Ok((marked, visited))
    }
    fn trace_throwable_causes(
        &self, mut current: Option<ObjectId>, marked: &mut [bool], visited: &mut usize, pending: usize,
    ) -> Result<(), HeapError> {
        // Each Throwable has at most one private cause edge. Walk it iteratively
        // without enqueuing a synthetic Value, charging the same work budget.
        while let Some(id) = current {
            if pending >= self.work_limit.saturating_sub(*visited) {
                return Err(HeapError::WorkLimit);
            }
            *visited += 1;
            let data = self.throwable(id)?.ok_or(HeapError::WrongKind)?;
            let seen = &mut marked[id.0.index()];
            if *seen { break; }
            *seen = true;
            current = data.previous;
        }
        Ok(())
    }

    // Slot order is deterministic; not a claim of PHP destructor ordering.
    pub(crate) fn unreachable_receiver(&self,roots:&[&Value],registered:&[(usize,ObjectId,usize)],work:&mut usize)->Result<Option<usize>,HeapError>{
        *work=work.checked_sub(self.slots.len()+registered.len()).ok_or(HeapError::WorkLimit)?;
        let (marked,visited)=self.trace(roots)?;
        *work=work.checked_sub(visited).ok_or(HeapError::WorkLimit)?;
        for (i,(_,id,_)) in registered.iter().enumerate().rev(){
            if !self.is_live(*id){return Err(HeapError::Stale)}
            if !marked[id.0.index()]{return Ok(Some(i))}
        }
        Ok(None)
    }
    fn next_finalizer(&self, marked: &[bool]) -> Option<ObjectId> {
        if self.finalizers.is_empty() { return None; }
        self.slots.iter().zip(marked).find_map(|(slot, keep)| {
            if *keep || !slot.node.as_ref().is_some_and(Node::is_object) { return None; }
            let id = ObjectId(slot.id);
            (self.finalizers.get(&id) == Some(&false)).then_some(id)
        })
    }
    fn sweep(&mut self, marked: Vec<bool>, visited: usize) -> Result<Collection, HeapError> {
        let (changes, total, visited) = self.prepare_property_release(&marked, visited)?;
        self.commit_property_release(changes, total)?;
        let mut result = Collection { objects:0, references:0, visited_values:visited };
        for (i,keep) in marked.into_iter().enumerate() {
            if keep { continue; }
            match &self.slots[i].node {
                Some(node) if node.is_object() => {
                    result.objects += 1;
                    if matches!(node, Node::Throwable(_)) && !self.traces.is_empty() {
                        self.traces.remove(&ObjectId(self.slots[i].id));
                    }
                    if !self.finalizers.is_empty() { let _ = self.finalizers.remove(&ObjectId(self.slots[i].id)); }
                },
                Some(Node::Reference(_)) => result.references += 1,
                _ => continue,
            }
            self.retire(i);
        }
        Ok(result)
    }
    /// Trace request-local object tables. A weak entry retains its payload only
    /// when both the table and the key are independently reachable. Revisit
    /// deferred edges until no newly retained payload can unlock another key.
    pub(crate) fn collect_units<'a>(&mut self,mut roots:Vec<&'a Value>,
        mut entries:Vec<(ObjectId,ObjectId,&'a Value)>,destructors:&[ObjectId],budget:usize)
        ->Result<(Option<ObjectId>,usize),HeapError>{
        if self.pending.is_some(){return Err(HeapError::FinalizerPending)}
        let mut work=0usize;
        loop{
            let (marked,visited)=self.trace(&roots)?;
            work=work.saturating_add(visited).saturating_add(entries.len());
            if work>budget{return Err(HeapError::Limit)}
            let before=roots.len();
            entries.retain(|&(map,key,v)|{
                if self.is_live(map)&&self.is_live(key)&&marked[map.0.index()]&&marked[key.0.index()]{
                    roots.push(v);
                    false
                }else{true}
            });
            if before!=roots.len(){continue}
            if let Some(&id)=destructors.iter().find(|id|self.is_live(**id)&&!marked[id.0.index()]){
                return Ok((Some(id),work))
            }
            if self.next_finalizer(&marked).is_some(){return Err(HeapError::FinalizationRequired)}
            let start=self.free_display_handles.len();
            let swept=self.sweep(marked,work)?;
            // A batch of unreachable objects releases descendants before
            // reusing the oldest handle in the batch. Keep the VM unchanged.
            self.free_display_handles[start..].reverse();
            return Ok((None,swept.visited_values))
        }
    }
    /// Legacy explicit GC; refuses to discard an object with a scheduled finalizer.
    pub fn collect(&mut self) -> Result<Collection, HeapError> {
        self.collect_with_roots(&[])
    }
    /// Borrow external roots only for this collection. Do not create heap root nodes,
    /// copy values, or retain their borrows during sweep. Registered roots still count.
    pub(crate) fn collect_with_roots(&mut self, external: &[&Value]) -> Result<Collection, HeapError> {
        if self.pending.is_some() { return Err(HeapError::FinalizerPending); }
        let (marked, visited) = self.trace(external)?;
        if self.next_finalizer(&marked).is_some() { return Err(HeapError::FinalizationRequired); }
        self.sweep(marked, visited)
    }
    /// Yield one finalizer without sweeping any node. No borrow escapes this call.
    /// While pending, collection is blocked, but root and property operations are allowed.
    /// Once finished, re-trace before choosing the next finalizer or sweeping.
    pub fn collect_step(&mut self) -> Result<CollectionStep, HeapError> {
        if self.pending.is_some() { return Err(HeapError::FinalizerPending); }
        let (marked, visited) = self.trace(&[])?;
        if let Some(id) = self.next_finalizer(&marked) {
            self.pending = Some(id);
            return Ok(CollectionStep::Finalize(id));
        }
        Ok(CollectionStep::Complete(self.sweep(marked, visited)?))
    }
}

#[cfg(test)]
mod borrowed_root_tests {
    use super::*;

    #[test]
    fn trace_storage_retires_with_its_throwable() {
        let mut heap = Heap::new(2, 0, 10);
        let first = heap.new_throwable(ThrowableClass::Exception, None, 0, None).unwrap();
        let trace = Trace { severity:1, filename:None, line: 6, frames: b"#0 {main}".to_vec(), argument_type_failure: false };
        heap.set_throwable_trace(first, trace).unwrap();
        heap.collect_with_roots(&[&Value::Object(first)]).unwrap();
        assert_eq!(heap.throwable_trace(first).unwrap().line, 6);
        heap.collect().unwrap();
        assert!(heap.throwable_trace(first).is_none());
        let next = heap.new_throwable(ThrowableClass::Exception, None, 0, None).unwrap();
        assert_ne!(first, next);
        assert!(heap.throwable_trace(next).is_none());
    }


    #[test]
    fn throwable_causes_share_the_collector_budget() {
        for work in [2, 3] {
            let mut heap = Heap::new(8, 0, work);
            let cause = heap.new_throwable(ThrowableClass::Exception, None, 0, None).unwrap();
            let middle = heap.new_throwable(ThrowableClass::Error, None, 0, Some(cause)).unwrap();
            let outer = heap.new_throwable(ThrowableClass::Exception, None, 0, Some(middle)).unwrap();
            let root = Value::Object(outer);
            let result = heap.collect_with_roots(&[&root]);
            if work == 2 {
                assert_eq!(result, Err(HeapError::WorkLimit));
            } else {
                assert_eq!(result.unwrap().visited_values, 3);
            }
            assert!(heap.is_live(cause) && heap.is_live(middle) && heap.is_live(outer));
        }
    }

    #[test]
    fn borrowed_and_registered_roots_are_combined() {
        let mut h=Heap::new(16,4,64);
        let a=h.object().unwrap(); let b=h.object().unwrap(); let c=h.object().unwrap();
        let k=ByteString::from_bytes(b"next",8).unwrap();
        h.set_property(a,&k,&Value::Object(b)).unwrap();
        let root=h.root(&Value::Object(c)).unwrap();
        let v=Value::Object(a);
        assert_eq!(h.collect_with_roots(&[&v]).unwrap().objects,0);
        h.remove_root(root).unwrap();
        assert_eq!(h.collect_with_roots(&[&v]).unwrap().objects,1);
        assert!(h.is_live(a)&&h.is_live(b)&&!h.is_live(c));
        assert_eq!(h.collect().unwrap().objects,2);
    }
    #[test]
    fn stale_external_root_and_budget_do_not_sweep() {
        let mut h=Heap::new(8,4,2);
        let a=h.object().unwrap(); let b=h.object().unwrap();
        let mut other=Heap::new(8,4,2); let foreign=Value::Object(other.object().unwrap());
        assert_eq!(h.collect_with_roots(&[&foreign]),Err(HeapError::Stale));
        let v=Value::Object(a); let k=ByteString::from_bytes(b"next",8).unwrap();
        h.set_property(a,&k,&Value::Object(b)).unwrap();
        assert_eq!(h.collect_with_roots(&[&v,&v]),Err(HeapError::WorkLimit));
        assert!(h.is_live(a)&&h.is_live(b));
    }
    #[test]
    fn borrowed_root_can_reach_nested_array_and_reference() {
        let mut h=Heap::new(8,4,64); let a=h.object().unwrap();
        let r=h.reference_for(&Value::Object(a)).unwrap();
        let mut arr=crate::PhpArray::new_segmented(4); arr.append(Value::Reference(r)).unwrap();
        let v=Value::Array(arr);
        assert_eq!(h.collect_with_roots(&[&v]).unwrap().objects,0);
        assert!(h.is_live(a));
        let c=h.collect().unwrap(); assert_eq!((c.objects,c.references),(1,1));
    }
    #[test]
    fn borrowed_collection_respects_finalizers() {
        let mut h=Heap::new(8,4,64); let a=h.object().unwrap(); let b=h.object().unwrap();
        h.register_finalizer(a).unwrap(); let v=Value::Object(a);
        assert_eq!(h.collect_with_roots(&[&v]).unwrap().objects,1); assert!(!h.is_live(b));
        assert_eq!(h.collect(),Err(HeapError::FinalizationRequired)); assert!(h.is_live(a));
    }
}

#[cfg(test)]
mod user_class_heap_tests {
    use super::*;
    #[test] fn class_lookup_exact_and_failure_preserves_field(){
        let mut h=Heap::new(8,4,64);
        let name=ByteString::from_bytes(b"x",8).unwrap();
        let id=h.class_object(1,&[(name.share(),Value::Int(3))]).unwrap();
        h.class_work.set(129);
        assert_eq!(h.set_property(id,&name,&Value::Int(8)),Err(HeapError::WorkLimit));
        assert_eq!(h.class_work.get(),129);
        assert!(matches!(&h.comparison_fields(id).unwrap().1[0].1,Value::Int(3)));
        h.class_work.set(130);
        h.set_property(id,&name,&Value::Int(8)).unwrap();
        assert_eq!(h.class_work.get(),0);
        assert!(matches!(&h.comparison_fields(id).unwrap().1[0].1,Value::Int(8)));
    }
    #[test] fn class_work_checked_and_not_saturated(){
        let h=Heap::new(4,4,64);
        assert_eq!(h.class_work.get(),crate::execution::CLASS_WORK);
        h.charge_class_work(crate::execution::CLASS_WORK-1).unwrap();
        assert_eq!(h.charge_class_work(2),Err(HeapError::WorkLimit));
        assert_eq!(h.class_work.get(),1);
        h.charge_class_work(1).unwrap();assert_eq!(h.class_work.get(),0);
    }
    #[test] fn class_tag_and_edges_follow_heap_identity(){
        let mut h=Heap::new(8,4,64);
        let k=ByteString::from_bytes(b"next",8).unwrap();
        let a=h.class_object(1,&[(k.share(),Value::Null)]).unwrap();
        let b=h.class_object(2,&[(k.share(),Value::Null)]).unwrap();
        let c=h.object().unwrap();
        assert_eq!(h.object_class(a),Ok(1));assert_eq!(h.object_class(b),Ok(2));assert_eq!(h.object_class(c),Ok(0));
        h.set_property(a,&k,&Value::Object(b)).unwrap();
        let root=h.root(&Value::Object(a)).unwrap();
        assert_eq!(h.collect().unwrap().objects,1);assert!(h.is_live(a)&&h.is_live(b));
        let mut other=Heap::new(8,4,64);let foreign=other.class_object(1,&[]).unwrap();
        assert_eq!(h.object_class(foreign),Err(HeapError::Stale));
        h.remove_root(root).unwrap();assert_eq!(h.collect().unwrap().objects,2);
        assert_eq!(h.object_class(a),Err(HeapError::Stale));
    }
    #[test] fn class_defaults_not_reference_cells_and_dynamic_rejected(){
        let mut h=Heap::new(8,4,64);let k=ByteString::from_bytes(b"x",8).unwrap();let bad=ByteString::from_bytes(b"y",8).unwrap();
        let defaults=[(k.share(),Value::Int(2))];
        let a=h.class_object(1,&defaults).unwrap();let b=h.class_object(1,&defaults).unwrap();
        let cell=h.reference_property(a,&k).unwrap();h.assign_reference(cell,&Value::Int(9)).unwrap();
        assert!(matches!(h.property(a,b"x").unwrap(),Some(Value::Int(9))));assert!(matches!(h.property(b,b"x").unwrap(),Some(Value::Int(2))));
        assert_eq!(h.set_property(a,&bad,&Value::Int(5)),Err(HeapError::WrongKind));
        assert_eq!(h.unset_property(a,b"x"),Err(HeapError::WrongKind));
        assert_eq!(h.comparison_fields(a).unwrap().1.len(),1);
    }
}


#[cfg(test)]
mod closure_environment_tests {
    use super::*;

    #[test]
    fn closure_keeps_captured_heap_identity_alive_until_unreachable() {
        let mut heap = Heap::new(16, 4, 1024);
        let captured = heap.object().expect("capture object");
        let closure = heap.create_closure(4, vec![(2, Value::Object(captured))])
            .expect("closure environment");
        let strong = Value::Object(closure);
        heap.collect_with_roots(&[&strong]).expect("trace capture");
        assert!(heap.is_live(captured), "closure must keep captured object alive");
        assert!(heap.is_live(closure), "closure identity is reachable");
        heap.collect().expect("retire unreachable environment");
        assert!(!heap.is_live(closure));
        assert!(!heap.is_live(captured));
    }

    #[test]
    fn captured_reference_cell_survives_creator_root_release() {
        let mut heap = Heap::new(16, 4, 512);
        let reference = heap.reference_for(&Value::Int(4)).expect("cell");
        let closure = heap.create_closure(2, vec![(0, Value::Reference(reference))]).expect("closure");
        let root = heap.root(&Value::Object(closure)).expect("root");
        heap.collect().expect("retain environment");
        assert!(matches!(heap.dereference(&Value::Reference(reference)).unwrap(), Value::Int(4)));
        heap.assign_reference(reference, &Value::Int(9)).expect("write shared cell");
        let captures = heap.closure_captures(closure).unwrap().unwrap();
        assert!(matches!(&captures[0].1, Value::Reference(id) if *id == reference));
        assert!(matches!(heap.dereference(&captures[0].1).unwrap(), Value::Int(9)));
        heap.remove_root(root).expect("remove root");
        heap.collect().expect("retire environment");
        assert!(!heap.is_live(closure));
        assert!(matches!(heap.dereference(&Value::Reference(reference)), Err(HeapError::Stale)));
    }

    #[test]
    fn flat_table_reference_is_not_eagerly_retired_while_closure_owns_it() {
        let mut heap = Heap::new(16, 4, 512);
        let table = PhpArray::new(8);
        let reference = heap.reference_flat_vm_table(&table).expect("table cell");
        let closure = heap.create_closure(1, vec![(0, Value::Reference(reference))]).expect("closure");
        heap.release_flat_vm_table_if_unbound(reference).expect("retain closure edge");
        assert!(matches!(heap.dereference(&Value::Reference(reference)).unwrap(), Value::Array(_)));
        let root = heap.root(&Value::Object(closure)).expect("root");
        heap.collect().expect("retain array by reference");
        assert!(matches!(heap.dereference(&Value::Reference(reference)).unwrap(), Value::Array(_)));
        heap.remove_root(root).expect("remove closure root");
        heap.collect().expect("retire reference and closure");
        assert!(matches!(heap.dereference(&Value::Reference(reference)), Err(HeapError::Stale)));
    }

    #[test]
    fn closure_environment_retains_an_independent_value_snapshot() {
        let mut heap = Heap::new(12, 2, 256);
        let original = Value::Int(3);
        let id = heap.create_closure(1, vec![(2, original.share())]).expect("create");
        let local_invocation_copy = Value::Int(4);
        assert!(matches!(local_invocation_copy, Value::Int(4)));
        assert!(matches!(original, Value::Int(3)));
        let entries = heap.closure_captures(id).expect("read").expect("closure");
        assert_eq!(entries.len(), 1);
        assert!(matches!(&entries[0].1, Value::Int(3)));
    }
}
