//! Root and cell operations. Failed insertions roll back direct bindings.
use super::direct_links::{binding, BindingKind};
use super::{Heap, HeapError, Node, PhpArray, ReferenceCell, ReferenceId, RootId, Value};
impl Heap {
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
        match self.node(root.0)? {
            Node::Root(v) => Ok(v),
            _ => Err(HeapError::WrongKind),
        }
    }
    fn raw_root_mut(&mut self, root: RootId) -> Result<&mut Value, HeapError> {
        match self.node_mut(root.0)? {
            Node::Root(v) => Ok(v),
            _ => Err(HeapError::WrongKind),
        }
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
                Node::Reference(cell) => Ok(&cell.payload),
                _ => Err(HeapError::WrongKind),
            },
            _ => Ok(value),
        }
    }
    pub fn read_root(&self, root: RootId) -> Result<&Value, HeapError> {
        self.dereference(self.raw_root(root)?)
    }
    pub(super) fn checked_assignment(&self, value: &Value) -> Result<Value, HeapError> {
        let v = self.dereference(value)?;
        self.validate(v)?;
        Ok(v.share())
    }
    pub(super) fn write_cell(&mut self, id: ReferenceId, value: Value) -> Result<(), HeapError> {
        match self.node_mut(id.0)? {
            Node::Reference(cell) => {
                cell.payload = value;
                Ok(())
            }
            _ => Err(HeapError::WrongKind),
        }
    }
    /// PHP assignment to a variable: write through an existing alias; do not create one.
    pub fn assign_root(&mut self, root: RootId, value: &Value) -> Result<(), HeapError> {
        let next = self.checked_assignment(value)?;
        let target = match self.raw_root(root)? {
            Value::Reference(r) => Some(*r),
            _ => None,
        };
        if let Some(id) = target {
            self.write_cell(id, next)
        } else {
            *self.raw_root_mut(root)? = next;
            Ok(())
        }
    }
    /// VM-owned slots use the same identity cells as registered heap roots.
    /// The VM supplies borrowed roots at allocation-pressure safepoints.
    pub(crate) fn reference_for(&mut self, value: &Value) -> Result<ReferenceId, HeapError> {
        if let Value::Reference(id) = value {
            self.dereference(value)?;
            return Ok(*id);
        }
        let payload = if matches!(value, Value::Undefined) {
            Value::Null
        } else {
            self.checked_assignment(value)?
        };
        self.insert(Node::Reference(ReferenceCell::new(payload)))
            .map(ReferenceId)
    }
    pub(crate) fn assign_reference(
        &mut self,
        id: ReferenceId,
        value: &Value,
    ) -> Result<(), HeapError> {
        let next = self.checked_assignment(value)?;
        self.write_cell(id, next)
    }
    // Closed flat VM domain only. Its verifier establishes that the array
    // contains scalar values / registered scalar cells, never a root cell.
    // Sharing a table handle here is not a logical table duplication.
    pub(crate) fn reference_flat_vm_table(
        &mut self,
        table: &PhpArray,
    ) -> Result<ReferenceId, HeapError> {
        self.insert(Node::Reference(ReferenceCell::new(Value::Array(
            table.share(),
        ))))
        .map(ReferenceId)
    }
    // In the closed domain all table cells have direct owners only. Once the
    // last direct binding disappears the acyclic payload must drop now, not
    // at a later GC: retaining it would keep semantic table links alive.
    // No arbitrary external handles, registered roots or properties exist in
    // this execution domain. Do not use this for the general identity heap.
    pub(crate) fn release_flat_vm_table_if_unbound(
        &mut self,
        id: ReferenceId,
    ) -> Result<(), HeapError> {
        if !matches!(self.node(id.0)?,Node::Reference(cell) if matches!(&cell.payload,Value::Array(_)))
        {
            return Ok(());
        }
        if self.direct_reference_links(id)?.total() == 0 {
            // Closure environments own edges, not register direct links.
            // Keep an array cell until the mark/sweep collector can decide
            // whether the capturing Closure itself remains reachable.
            let mut work = 0usize;
            for slot in &self.slots {
                work = work
                    .checked_add(1)
                    .filter(|n| *n <= self.limits.work)
                    .ok_or(HeapError::WorkLimit)?;
                if let Some(Node::Closure { captures, .. }) = &slot.node {
                    work = work
                        .checked_add(captures.len())
                        .filter(|n| *n <= self.limits.work)
                        .ok_or(HeapError::WorkLimit)?;
                    if captures
                        .iter()
                        .any(|(_, value)| matches!(value, Value::Reference(link) if *link == id))
                    {
                        return Ok(());
                    }
                }
            }
            if self.tracked_table_element_links(id)? != 0 {
                return Err(HeapError::WrongKind);
            }
            self.retire(id.0.index());
        }
        Ok(())
    }
    /// VM-only mutable access to a checked cell. The VM inserts only validated, execution-local values.
    pub(crate) fn reference_value_mut(&mut self, id: ReferenceId) -> Result<&mut Value, HeapError> {
        match self.node_mut(id.0)? {
            Node::Reference(cell) => Ok(&mut cell.payload),
            _ => Err(HeapError::WrongKind),
        }
    }
    /// Bind two existing variable slots to the same reference cell (not a reference chain).
    pub fn bind_alias(&mut self, target: RootId, source: RootId) -> Result<(), HeapError> {
        let old_target = binding(self.raw_root(target)?);
        let old_source = binding(self.raw_root(source)?);
        if target == source {
            return Ok(());
        }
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
}
