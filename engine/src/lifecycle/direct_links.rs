//! Incremental accounting of direct owned bindings; excludes array elements.
//! This is not a Zend refcount or a COW authorization.
use super::{Heap, HeapError, Node, ReferenceId};
use crate::Value;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DirectReferenceLinks {
    roots: u32,
    properties: u32,
    registers: u32,
}
impl DirectReferenceLinks {
    pub fn roots(self) -> u32 { self.roots }
    pub fn properties(self) -> u32 { self.properties }
    pub fn registers(self) -> u32 { self.registers }
    pub fn total(self) -> u64 { u64::from(self.roots) + u64::from(self.properties) + u64::from(self.registers) }
    fn count_mut(&mut self, kind: BindingKind) -> &mut u32 {
        match kind { BindingKind::Root => &mut self.roots, BindingKind::Property => &mut self.properties, BindingKind::Register => &mut self.registers }
    }
}
#[derive(Debug)]
pub(super) struct ReferenceCell {
    pub(super) payload: Value,
    links: DirectReferenceLinks,
    pub(super) table_anchor: Option<super::table_ownership::TableAnchor>,
}
impl ReferenceCell {
    pub(super) fn new(payload: Value) -> Self { Self { payload, links: DirectReferenceLinks::default(), table_anchor: None } }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum BindingKind { Root, Property, Register }
pub(crate) fn binding(v: &Value) -> Option<ReferenceId> {
    match v { Value::Reference(id) => Some(*id), _ => None }
}
impl Heap {
    /// Direct registered roots, retained object fields and VM register locations.
    /// A snapshot, not a lifetime guarantee. Excludes elements, arbitrary external
    /// handles and logical PHP temporary classification. Never use to collapse COW.
    pub fn direct_reference_links(&self, id: ReferenceId) -> Result<DirectReferenceLinks, HeapError> {
        match self.node(id.0)? { Node::Reference(cell) => Ok(cell.links), _ => Err(HeapError::WrongKind) }
    }
    fn set_direct_links(&mut self, id: ReferenceId, links: DirectReferenceLinks) -> Result<(), HeapError> {
        // All callers preflight IDs under the same exclusive heap borrow. No
        // allocation, callback or retirement can intervene before this commit.
        match self.node_mut(id.0)? {
            Node::Reference(cell) => { cell.links = links; Ok(()) },
            _ => Err(HeapError::WrongKind),
        }
    }
    pub(crate) fn transition_direct_link(&mut self, kind: BindingKind, old: Option<ReferenceId>, new: Option<ReferenceId>) -> Result<(), HeapError> {
        if old == new { if let Some(id) = old { self.direct_reference_links(id)?; } return Ok(()); }
        // One endpoint and no aggregate property count: validate and commit
        // under one borrow. Rebinding two cells still needs both preflights.
        if kind != BindingKind::Property {
            if let (Some(id),None)|(None,Some(id))=(old,new) {
                let Node::Reference(cell)=self.node_mut(id.0)? else{return Err(HeapError::WrongKind)};
                let count=cell.links.count_mut(kind);
                *count=if new.is_some() {count.checked_add(1).ok_or(HeapError::Limit)?}
                       else {count.checked_sub(1).ok_or(HeapError::WrongKind)?};
                return Ok(());
            }
        }
        let mut before = None;
        let mut after = None;
        if let Some(id) = old {
            let mut links = self.direct_reference_links(id)?;
            let count = links.count_mut(kind);
            *count = count.checked_sub(1).ok_or(HeapError::WrongKind)?;
            before = Some((id, links));
        }
        if let Some(id) = new {
            let mut links = self.direct_reference_links(id)?;
            let count = links.count_mut(kind);
            *count = count.checked_add(1).ok_or(HeapError::Limit)?;
            after = Some((id, links));
        }
        let property_total = if kind == BindingKind::Property {
            match (old, new) {
                (None, Some(_)) => self.direct_property_links.checked_add(1).ok_or(HeapError::Limit)?,
                (Some(_), None) => self.direct_property_links.checked_sub(1).ok_or(HeapError::WrongKind)?,
                _ => self.direct_property_links,
            }
        } else { self.direct_property_links };
        if let Some((id, links)) = before { self.set_direct_links(id, links)?; }
        if let Some((id, links)) = after { self.set_direct_links(id, links)?; }
        self.direct_property_links = property_total;
        Ok(())
    }
    /// Count the aliases added by the copied property table before allocating
    /// the clone. The source links stay unchanged if allocation fails.
    pub(super) fn prepare_property_clone(&self, fields: &[(crate::ByteString, Value)]) -> Result<(HashMap<ReferenceId, DirectReferenceLinks>, usize), HeapError> {
        let mut changes = HashMap::new();
        let mut total = self.direct_property_links;
        for (_, value) in fields {
            let Some(id) = binding(value) else { continue };
            if !changes.contains_key(&id) {
                changes.try_reserve(1).map_err(|_| HeapError::Allocation)?;
                changes.insert(id, self.direct_reference_links(id)?);
            }
            let links = changes.get_mut(&id).ok_or(HeapError::WrongKind)?;
            links.properties = links.properties.checked_add(1).ok_or(HeapError::Limit)?;
            total = total.checked_add(1).ok_or(HeapError::Limit)?;
        }
        Ok((changes, total))
    }

    /// Preflight removals from doomed objects before retiring *any* cell.
    /// Retained, even unreachable objects keep their links until sweep commits.
    /// No extra scan when there are no direct property bindings.
    pub(super) fn prepare_property_release(&self, marked: &[bool], visited: usize) -> Result<(HashMap<ReferenceId, DirectReferenceLinks>, usize, usize), HeapError> {
        let mut changes = HashMap::new();
        let mut total = self.direct_property_links;
        let mut work = visited;
        if total == 0 { return Ok((changes, total, work)); }
        work = work.checked_add(self.slots.len()).filter(|n| *n <= self.limits.work).ok_or(HeapError::WorkLimit)?;
        for (slot, keep) in self.slots.iter().zip(marked) {
            if *keep { continue; }
            if let Some(Node::Object { fields, .. }) = &slot.node {
                work = work.checked_add(fields.len()).filter(|n| *n <= self.limits.work).ok_or(HeapError::WorkLimit)?;
                for (_, value) in fields {
                    if let Some(id) = binding(value) {
                        if !changes.contains_key(&id) {
                            changes.try_reserve(1).map_err(|_| HeapError::Allocation)?;
                            let _ = changes.insert(id, self.direct_reference_links(id)?);
                        }
                        let links = changes.get_mut(&id).ok_or(HeapError::WrongKind)?;
                        links.properties = links.properties.checked_sub(1).ok_or(HeapError::WrongKind)?;
                        total = total.checked_sub(1).ok_or(HeapError::WrongKind)?;
                    }
                }
            }
        }
        work = work.checked_add(changes.len()).filter(|n| *n <= self.limits.work).ok_or(HeapError::WorkLimit)?;
        Ok((changes, total, work))
    }
    pub(super) fn commit_property_links(&mut self, changes: HashMap<ReferenceId, DirectReferenceLinks>, total: usize) -> Result<(), HeapError> {
        for (id, links) in changes { self.set_direct_links(id, links)?; }
        self.direct_property_links = total;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ByteString, PhpArray};
    use crate::lifecycle::CollectionStep;
    fn heap() -> Heap { Heap::new(64, 4, 4096) }
    fn key(name: &[u8]) -> ByteString { ByteString::from_bytes(name, 16).unwrap() }
    fn counts(h: &Heap, id: ReferenceId) -> (u32, u32, u32) {
        let links = h.direct_reference_links(id).unwrap();
        (links.roots(), links.properties(), links.registers())
    }
    // Independent recomputation over all retained nodes, not only reachable ones.
    fn audit(h: &Heap, registers: &[&Value]) {
        let mut expected = HashMap::<ReferenceId, (u32,u32,u32)>::new();
        let mut properties = 0usize;
        for slot in &h.slots {
            match &slot.node {
                Some(Node::Root(Value::Reference(id))) => expected.entry(*id).or_default().0 += 1,
                Some(Node::Object { fields, .. }) => for (_, value) in fields {
                    if let Value::Reference(id) = value {
                        expected.entry(*id).or_default().1 += 1;
                        properties += 1;
                    }
                },
                _ => (),
            }
        }
        for v in registers {
            if let Value::Reference(id) = v { expected.entry(*id).or_default().2 += 1; }
        }
        assert_eq!(properties, h.direct_property_links);
        for slot in &h.slots {
            if matches!(&slot.node, Some(Node::Reference(_))) {
                let id = ReferenceId(slot.id);
                assert_eq!(counts(h,id), expected.remove(&id).unwrap_or_default());
            }
        }
        assert!(expected.is_empty());
    }
    #[test]
    fn root_rebind_and_value_copy() {
        let mut h = heap();
        let a = h.root(&Value::Int(1)).unwrap(); let b = h.root(&Value::Null).unwrap();
        let c = h.root(&Value::Int(2)).unwrap(); let d = h.root(&Value::Null).unwrap();
        h.bind_alias(b,a).unwrap(); h.bind_alias(d,c).unwrap();
        let first = binding(h.raw_root(a).unwrap()).unwrap(); let second = binding(h.raw_root(c).unwrap()).unwrap();
        assert_eq!(counts(&h, first), (2,0,0));
        let raw = h.raw_root(a).unwrap().share(); let copy = raw.share();
        assert_eq!(binding(&copy), Some(first)); assert_eq!(counts(&h,first),(2,0,0));
        h.bind_alias(b,a).unwrap(); h.bind_alias(a,a).unwrap();
        h.bind_alias(b,c).unwrap();
        assert_eq!(counts(&h,first),(1,0,0)); assert_eq!(counts(&h,second),(3,0,0));
        h.assign_root(b,&raw).unwrap(); assert_eq!(counts(&h,second),(3,0,0));
        let e = h.root(&copy).unwrap(); assert_eq!(counts(&h,first),(2,0,0));
        h.remove_root(e).unwrap(); h.remove_root(a).unwrap(); audit(&h,&[]);
        assert_eq!(counts(&h,first),(0,0,0));
        assert_eq!(h.collect().unwrap().references,1);
        assert_eq!(h.direct_reference_links(first),Err(HeapError::Stale)); audit(&h,&[]);
    }
    #[test]
    fn failed_root_allocation_rolls_back() {
        let mut h = Heap::new(3,4,32);
        let a=h.root(&Value::Int(3)).unwrap(); let b=h.root(&Value::Null).unwrap(); h.bind_alias(b,a).unwrap();
        let raw=h.raw_root(a).unwrap().share(); let id=binding(&raw).unwrap();
        assert_eq!(h.root(&raw),Err(HeapError::Limit)); assert_eq!(counts(&h,id),(2,0,0)); audit(&h,&[]);
    }
    #[test]
    fn property_rebind_write_through_and_unset() {
        let mut h=heap(); let a=h.reference_for(&Value::Int(1)).unwrap(); let b=h.reference_for(&Value::Int(2)).unwrap();
        let o=h.object().unwrap(); let x=key(b"x"); let y=key(b"y");
        h.bind_property(o,&x,a).unwrap(); h.bind_property(o,&y,a).unwrap(); h.bind_property(o,&y,a).unwrap();
        assert_eq!(counts(&h,a),(0,2,0)); h.bind_property(o,&x,b).unwrap();
        h.set_property(o,&x,&Value::Int(9)).unwrap(); assert!(matches!(h.dereference(&Value::Reference(b)).unwrap(),Value::Int(9)));
        assert_eq!(counts(&h,a),(0,1,0)); assert_eq!(counts(&h,b),(0,1,0));
        h.unset_property(o,b"x").unwrap(); h.unset_property(o,b"missing").unwrap();
        assert_eq!(counts(&h,b),(0,0,0)); audit(&h,&[]);
    }
    #[test]
    fn property_creation_failures_do_not_create_links() {
        let mut h=Heap::new(8,1,64); let a=h.reference_for(&Value::Int(1)).unwrap(); let o=h.object().unwrap();
        h.bind_property(o,&key(b"x"),a).unwrap();
        assert_eq!(h.bind_property(o,&key(b"y"),a),Err(HeapError::Limit));
        let mut other=heap(); let foreign=other.reference_for(&Value::Int(2)).unwrap();
        assert_eq!(h.bind_property(o,&key(b"x"),foreign),Err(HeapError::Stale));
        assert_eq!(counts(&h,a),(0,1,0)); audit(&h,&[]);
    }
    #[test]
    fn unreachable_cycle_preserves_link_until_sweep() {
        let mut h=heap(); let id=h.reference_for(&Value::Int(1)).unwrap();
        let r=h.root(&Value::Reference(id)).unwrap(); let o=h.object().unwrap();
        h.set_property(o,&key(b"self"),&Value::Object(o)).unwrap(); h.bind_property(o,&key(b"x"),id).unwrap();
        let reach=h.reference_topology(&[],4096).unwrap(); assert_eq!(reach.links(id).unwrap().total(),1);
        assert_eq!(counts(&h,id),(1,1,0)); audit(&h,&[]);
        assert_eq!(h.collect().unwrap().objects,1); assert_eq!(counts(&h,id),(1,0,0)); audit(&h,&[]);
        h.remove_root(r).unwrap(); assert_eq!(h.collect().unwrap().references,1);
    }
    #[test]
    fn finalization_deferral_and_resurrection_keep_links() {
        let mut h=heap(); let id=h.reference_for(&Value::Int(1)).unwrap(); let o=h.object().unwrap();
        h.bind_property(o,&key(b"x"),id).unwrap(); h.register_finalizer(o).unwrap();
        assert_eq!(h.collect_step().unwrap(),CollectionStep::Finalize(o)); assert_eq!(counts(&h,id),(0,1,0));
        assert_eq!(h.collect(),Err(HeapError::FinalizerPending));
        let r=h.root(&Value::Object(o)).unwrap(); h.finish_finalizer(o).unwrap();
        assert!(matches!(h.collect_step().unwrap(),CollectionStep::Complete(c) if c.objects==0)); audit(&h,&[]);
        assert_eq!(counts(&h,id),(0,1,0)); h.remove_root(r).unwrap();
        assert!(matches!(h.collect_step().unwrap(),CollectionStep::Complete(c) if c.objects==1 && c.references==1)); audit(&h,&[]);
    }
    #[test]
    fn doomed_cell_before_doomed_objects_is_safe() {
        let mut h=heap(); let id=h.reference_for(&Value::Null).unwrap();
        for _ in 0..3 { let o=h.object().unwrap(); h.bind_property(o,&key(b"x"),id).unwrap(); }
        audit(&h,&[]); let c=h.collect().unwrap(); assert_eq!((c.objects,c.references),(3,1)); audit(&h,&[]);
    }
    #[test]
    fn release_budget_failure_changes_nothing() {
        let mut h=Heap::new(8,4,4); let id=h.reference_for(&Value::Int(1)).unwrap();
        let r=h.root(&Value::Reference(id)).unwrap(); let o=h.object().unwrap(); h.bind_property(o,&key(b"x"),id).unwrap();
        assert_eq!(h.collect(),Err(HeapError::WorkLimit)); assert!(h.is_live(o)); assert_eq!(counts(&h,id),(1,1,0)); audit(&h,&[]);
        h.unset_property(o,b"x").unwrap(); assert_eq!(h.collect().unwrap().objects,1); h.remove_root(r).unwrap();
    }
    #[test]
    fn elements_not_in_direct_counts() {
        let mut h=heap(); let id=h.reference_for(&Value::Int(1)).unwrap();
        for segmented in [false,true] {
            let mut arr=if segmented{PhpArray::new_segmented(4)}else{PhpArray::new(4)};
            arr.append(Value::Reference(id)).unwrap(); let v=Value::Array(arr); let root=h.root(&v).unwrap();
            assert_eq!(counts(&h,id),(0,0,0)); assert_eq!(h.reference_topology(&[],4096).unwrap().links(id).unwrap().elements(),1);
            audit(&h,&[]); h.remove_root(root).unwrap();
        }
    }
    #[test]
    fn failed_transition_does_not_release_old_binding() {
        let mut h=heap(); let id=h.reference_for(&Value::Int(1)).unwrap(); let v=Value::Reference(id);
        h.transition_direct_link(BindingKind::Register,None,Some(id)).unwrap();
        let mut other=heap(); let foreign=other.reference_for(&Value::Int(2)).unwrap();
        assert_eq!(h.transition_direct_link(BindingKind::Register,Some(id),Some(foreign)),Err(HeapError::Stale));
        assert_eq!(h.transition_direct_link(BindingKind::Property,Some(id),None),Err(HeapError::WrongKind));
        audit(&h,&[&v]); h.transition_direct_link(BindingKind::Register,Some(id),None).unwrap(); audit(&h,&[]);
    }
}
