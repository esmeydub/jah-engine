//! Explicit logical-table element ownership. A token belongs to an entry in
//! a logical table, never to a Value handle or to a physical segment.
//! The anchor does not own the reference payload or make it a GC root.
use super::{Heap, HeapError, Node, ReferenceId};
use crate::{ArrayKey, DataError, PhpArray, Value};
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableLinkError { Heap(HeapError), Data(DataError) }
impl From<HeapError> for TableLinkError { fn from(e: HeapError) -> Self { Self::Heap(e) } }
impl From<DataError> for TableLinkError { fn from(e: DataError) -> Self { Self::Data(e) } }

// A dedicated Rc allocation has exactly one anchor in the heap and one
// strong owner per registered element. There are no public Clone operations.
// The limit includes the anchor; keep well below Rc's overflow boundary.
const OWNER_LIMIT: usize = if usize::BITS > 32 { u32::MAX as usize } else { isize::MAX as usize };
#[derive(Debug)]
pub(crate) struct TableElementLink { id: ReferenceId, owner: Rc<()> }
impl TableElementLink {
    fn acquire(id: ReferenceId, owner: &Rc<()>) -> Result<Self, DataError> {
        if Rc::strong_count(owner) >= OWNER_LIMIT { return Err(DataError::LimitExceeded); }
        Ok(Self { id, owner: Rc::clone(owner) })
    }
    pub(crate) fn id(&self) -> ReferenceId { self.id }
    pub(crate) fn try_duplicate(&self) -> Result<Self, DataError> { Self::acquire(self.id, &self.owner) }
}
impl Heap {
    /// Number of explicitly registered element locations in currently retained
    /// logical table allocations. Not an exact Zend reference count: raw
    /// Value::Reference entries and VM temporaries are not counted here.
    /// Does not keep the referenced cell alive or authorize semantic COW.
    pub fn tracked_table_element_links(&self, id: ReferenceId) -> Result<usize, HeapError> {
        match self.node(id.0)? {
            Node::Reference(cell) => Ok(cell.table_anchor.as_ref().map_or(0, |a| Rc::strong_count(a) - 1)),
            _ => Err(HeapError::WrongKind),
        }
    }
    /// Internal-engine building block, not PHP assignment. Replace the raw
    /// slot with an explicitly tracked link to a checked live cell. Existing
    /// physical COW preserves links, WITHOUT Zend's single-link collapse.
    /// External table handles are not roots; callers must register them with
    /// the heap if they must survive collection. This does not validate every
    /// pre-existing entry of an external array (root/property publication does).
    pub fn bind_table_element(&mut self, table: &mut PhpArray, key: ArrayKey, id: ReferenceId) -> Result<Option<Value>, TableLinkError> {
        let link = match self.node_mut(id.0)? {
            Node::Reference(cell) => TableElementLink::acquire(id, cell.table_anchor.get_or_insert_with(|| Rc::new(())))?,
            _ => return Err(HeapError::WrongKind.into()),
        };
        Ok(table.set_linked(key, link)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ByteString;
    fn heap() -> Heap { Heap::new(64, 8, 4096) }
    fn count(h: &Heap, id: ReferenceId) -> usize { h.tracked_table_element_links(id).unwrap() }
    fn key(i: i64) -> ArrayKey { ArrayKey::int(i) }
    fn cell(h: &mut Heap) -> ReferenceId { h.reference_for(&Value::Int(10)).unwrap() }
    fn table(segmented: bool, limit: usize) -> PhpArray {
        if segmented { PhpArray::new_segmented(limit) } else { PhpArray::new(limit) }
    }
    #[test]
    fn sharing_one_table_and_separating_two_tables() {
        for segmented in [false, true] {
            let mut h=heap(); let id=cell(&mut h); let mut a=table(segmented, 4);
            h.bind_table_element(&mut a,key(0),id).unwrap(); a.append(Value::Int(1)).unwrap();
            let mut b=a.share(); assert_eq!(count(&h,id),1);
            b.set(key(1),Value::Int(2)).unwrap(); assert_eq!(count(&h,id),2);
            assert!(matches!(a.get(&key(0)),Some(Value::Reference(r)) if *r==id));
            drop(b); assert_eq!(count(&h,id),1); drop(a); assert_eq!(count(&h,id),0);
        }
    }
    #[test]
    fn different_tables_share_physical_segment() {
        let mut h=heap(); let id=cell(&mut h); let mut a=table(true, 257);
        for _ in 0..257 { a.append(Value::Int(0)).unwrap(); }
        h.bind_table_element(&mut a,key(0),id).unwrap(); let mut b=a.share();
        b.set(key(256),Value::Int(2)).unwrap();
        assert_eq!(a.shared_segments(&b),Some(1)); assert_eq!(count(&h,id),2);
        b.set(key(0),Value::Int(3)).unwrap(); assert_eq!(count(&h,id),1);
        assert!(matches!(a.get(&key(0)),Some(Value::Reference(r)) if *r==id));
    }
    #[test]
    fn rebind_and_remove_and_nonowning_result() {
        let mut h=heap(); let id=cell(&mut h); let other=cell(&mut h); let mut a=table(false,4);
        h.bind_table_element(&mut a,key(0),id).unwrap();
        h.bind_table_element(&mut a,key(1),id).unwrap(); assert_eq!(count(&h,id),2);
        h.bind_table_element(&mut a,key(0),id).unwrap(); assert_eq!(count(&h,id),2);
        let old=h.bind_table_element(&mut a,key(0),other).unwrap();
        assert!(matches!(old,Some(Value::Reference(r)) if r==id)); assert_eq!(count(&h,id),1);
        assert_eq!(count(&h,other),1); let removed=a.remove(&key(1)).unwrap();
        assert!(matches!(removed,Some(Value::Reference(r)) if r==id)); assert_eq!(count(&h,id),0);
        a.set(key(0),Value::Null).unwrap(); assert_eq!(count(&h,other),0);
    }
    #[test]
    fn raw_values_are_not_element_owners() {
        let mut h=heap(); let id=cell(&mut h); let mut a=table(false,4);
        a.append(Value::Reference(id)).unwrap(); assert_eq!(count(&h,id),0);
        h.bind_table_element(&mut a,key(0),id).unwrap(); assert_eq!(count(&h,id),1);
        let raw=a.get(&key(0)).unwrap().share(); a.set(key(0),raw).unwrap();
        assert_eq!(count(&h,id),0); assert!(a.has_identity_edges());
    }
    #[test]
    fn failed_insert_retains_original_table() {
        let mut h=heap(); let id=cell(&mut h); let other=cell(&mut h); let mut a=table(true,1);
        h.bind_table_element(&mut a,key(0),id).unwrap(); let mut b=a.share();
        assert_eq!(h.bind_table_element(&mut b,key(1),other).unwrap_err(),TableLinkError::Data(DataError::LimitExceeded));
        assert!(a.shares_storage(&b)); assert_eq!(count(&h,id),1); assert_eq!(count(&h,other),0);
    }
    #[test]
    fn explicit_conversion_and_promotion() {
        let mut h=heap(); let id=cell(&mut h); let mut a=table(false,8);
        h.bind_table_element(&mut a,key(0),id).unwrap();
        assert!(a.prepare_segmented().unwrap()); assert_eq!(count(&h,id),1);
        let mut b=a.share(); assert!(b.prepare_contiguous().unwrap()); assert_eq!(count(&h,id),2);
        a.set(ArrayKey::bytes(b"x"),Value::Int(1)).unwrap(); assert_eq!(count(&h,id),2);
        assert!(!a.is_packed()); a.remove(&key(0)).unwrap(); assert_eq!(count(&h,id),1);
        drop(b); assert_eq!(count(&h,id),0);
    }
    #[test]
    fn mixed_binary_keys_and_duplicate_table() {
        let mut h=heap(); let id=cell(&mut h); let mut a=table(false,8); let k=ArrayKey::bytes(b"\0\xff");
        h.bind_table_element(&mut a,k.clone(),id).unwrap(); let mut b=a.duplicate_table().unwrap();
        assert_eq!(count(&h,id),2); b.remove(&k).unwrap(); assert_eq!(count(&h,id),1);
        a.remove(&k).unwrap(); assert_eq!(count(&h,id),0);
    }
    #[test]
    fn shared_child_is_one_table_until_child_separation() {
        let mut h=heap(); let id=cell(&mut h); let mut child=table(true,4);
        h.bind_table_element(&mut child,key(0),id).unwrap();
        let mut a=table(false,4); a.append(Value::Array(child)).unwrap();
        let b=a.duplicate_table().unwrap(); assert_eq!(count(&h,id),1);
        let Some(Value::Array(c))=a.get(&key(0)) else { panic!("child") };
        let mut c=c.share(); c.append(Value::Int(1)).unwrap(); assert_eq!(count(&h,id),2);
        a.set(key(0),Value::Array(c)).unwrap(); drop(b); assert_eq!(count(&h,id),1);
    }
    #[test]
    fn retained_object_and_sweep_drop_link() {
        let mut h=heap(); let id=cell(&mut h); let root=h.root(&Value::Reference(id)).unwrap();
        let o=h.object().unwrap(); let mut a=table(false,4);
        h.bind_table_element(&mut a,key(0),id).unwrap(); let k=ByteString::from_bytes(b"a",4).unwrap();
        h.set_property(o,&k,&Value::Array(a)).unwrap(); assert_eq!(count(&h,id),1);
        assert_eq!(h.direct_reference_links(id).unwrap().roots(),1);
        assert_eq!(h.collect().unwrap().objects,1); assert_eq!(count(&h,id),0);
        h.remove_root(root).unwrap(); assert_eq!(h.collect().unwrap().references,1);
        assert_eq!(h.tracked_table_element_links(id),Err(HeapError::Stale));
    }
    #[test]
    fn tracked_table_is_not_a_gc_root_and_foreign_is_rejected() {
        let mut h=heap(); let mut foreign=heap(); let id=cell(&mut h); let mut a=table(false,4);
        assert_eq!(foreign.bind_table_element(&mut a,key(0),id).unwrap_err(),TableLinkError::Heap(HeapError::Stale));
        h.bind_table_element(&mut a,key(0),id).unwrap(); assert_eq!(h.collect().unwrap().references,1);
        assert_eq!(h.tracked_table_element_links(id),Err(HeapError::Stale));
        let newer=cell(&mut h); assert_eq!(count(&h,newer),0); drop(a); assert_eq!(count(&h,newer),0);
    }
    #[test]
    fn deferred_finalization_keeps_table_links_until_sweep() {
        use crate::lifecycle::CollectionStep;
        let mut h=heap(); let id=cell(&mut h); let root=h.root(&Value::Reference(id)).unwrap();
        let o=h.object().unwrap(); let mut a=table(true,4);
        h.bind_table_element(&mut a,key(0),id).unwrap();
        let k=ByteString::from_bytes(b"a",4).unwrap(); h.set_property(o,&k,&Value::Array(a)).unwrap();
        h.register_finalizer(o).unwrap();
        assert_eq!(h.collect_step().unwrap(),CollectionStep::Finalize(o)); assert_eq!(count(&h,id),1);
        h.finish_finalizer(o).unwrap();
        assert!(matches!(h.collect_step().unwrap(),CollectionStep::Complete(c) if c.objects==1));
        assert_eq!(count(&h,id),0); h.remove_root(root).unwrap();
    }
    #[test]
    fn release_does_not_require_live_anchor_cell() {
        let mut h=heap(); let id=cell(&mut h); let mut a=table(false,4);
        h.bind_table_element(&mut a,key(0),id).unwrap();
        let o=h.object().unwrap(); let k=ByteString::from_bytes(b"a",4).unwrap();
        h.set_property(o,&k,&Value::Array(a)).unwrap();
        let report=h.collect().unwrap(); assert_eq!(report.references,1); assert_eq!(report.objects,1);
        assert_eq!(h.tracked_table_element_links(id),Err(HeapError::Stale));
    }
    #[test]
    fn registered_table_root_keeps_cell_alive() {
        let mut h=heap(); let id=cell(&mut h); let mut a=table(false,4);
        h.bind_table_element(&mut a,key(0),id).unwrap(); let root=h.root(&Value::Array(a)).unwrap();
        assert_eq!(h.collect().unwrap().references,0); assert_eq!(count(&h,id),1);
        h.remove_root(root).unwrap(); assert_eq!(count(&h,id),0); assert_eq!(h.collect().unwrap().references,1);
    }
}
