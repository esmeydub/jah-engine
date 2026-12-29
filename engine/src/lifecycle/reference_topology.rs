//! Read-only, bounded inventory of reachable logical reference locations.
//! Not Zend's live refcount, not a collector, and not a mutation authority.
use super::{Heap, HeapError, Id, Node, ReferenceId};
use crate::{PhpArray, Value};
use crate::array::TableIdentity;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ReferenceLinks {
    roots: usize,
    properties: usize,
    captures: usize,
    elements: usize,
    payloads: usize,
}
impl ReferenceLinks {
    pub fn roots(self) -> usize { self.roots }
    pub fn properties(self) -> usize { self.properties }
    /// Reachable reference occurrences held by Closure environments.
    pub fn captures(self) -> usize { self.captures }
    pub fn elements(self) -> usize { self.elements }
    pub fn payloads(self) -> usize { self.payloads }
    pub fn total(self) -> usize { self.roots + self.properties + self.captures + self.elements + self.payloads }
}
#[derive(Debug)]
pub struct ReferenceTopology {
    links: HashMap<ReferenceId, ReferenceLinks>,
    pub distinct_tables: usize,
    pub visited_values: usize,
    pub work_used: usize,
}
impl ReferenceTopology {
    /// Absence means no reachable occurrence was observed, not that an ID is dead.
    pub fn links(&self, id: ReferenceId) -> Option<ReferenceLinks> { self.links.get(&id).copied() }
    pub fn distinct_references(&self) -> usize { self.links.len() }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReferenceCopyAction {
    PreserveMultiple,
    PreserveDirectSelf,
    SingleReachableLinkCandidate,
}
#[derive(Debug, PartialEq, Eq)]
pub struct ReferenceCopyPreview {
    /// Ordered source positions, not keys. Only direct reference entries appear.
    pub entries: Vec<(usize, ReferenceCopyAction)>,
    pub work_used: usize,
}
#[derive(Clone, Copy)]
enum Location { Root, Property, Capture, Element, Payload }
// Identify an actual borrowed root slot, not its contents. Equality and hashing
// are safe standard-library identity operations on live shared borrows.
struct RootLocation<'a>(&'a Value);
impl PartialEq for RootLocation<'_> {
    fn eq(&self, other: &Self) -> bool { std::ptr::eq(self.0, other.0) }
}
impl Eq for RootLocation<'_> {}
impl Hash for RootLocation<'_> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) { std::ptr::hash(self.0, state); }
}
fn once<T: Eq + Hash>(set: &mut HashSet<T>, key: T) -> Result<bool, HeapError> {
    if set.contains(&key) { return Ok(false); }
    set.try_reserve(1).map_err(|_| HeapError::Allocation)?;
    Ok(set.insert(key))
}
fn charge(remaining: &mut usize, amount: usize) -> Result<(), HeapError> {
    *remaining = remaining.checked_sub(amount).ok_or(HeapError::WorkLimit)?;
    Ok(())
}
fn push<'a>(stack: &mut Vec<(&'a Value, Location)>, remaining: &mut usize, v: &'a Value, loc: Location) -> Result<(), HeapError> {
    charge(remaining, 1)?;
    stack.try_reserve(1).map_err(|_| HeapError::Allocation)?;
    stack.push((v, loc));
    Ok(())
}
struct Scan<'a> {
    report: ReferenceTopology,
    tables: HashSet<TableIdentity<'a>>,
    remaining: usize,
}
impl Heap {
    /// Inventory of registered roots plus caller-supplied independent root slots.
    /// The caller must supply all intended roots, not interior borrows or scratch
    /// temporaries. Repeated borrows of the same root slot are deduplicated.
    /// Unreachable heap nodes are excluded. No GC, copies, mutations or callbacks.
    pub fn reference_topology(&self, external: &[&Value], max_work: usize) -> Result<ReferenceTopology, HeapError> {
        Ok(self.scan_reference_topology(external, max_work)?.report)
    }
    fn scan_reference_topology<'a>(&'a self, external: &[&'a Value], max_work: usize) -> Result<Scan<'a>, HeapError> {
        let budget = max_work.min(self.limits.work);
        let mut remaining = budget;
        let mut roots = HashSet::new();
        let mut tables = HashSet::new();
        let mut nodes: HashSet<Id> = HashSet::new();
        let mut links: HashMap<ReferenceId, ReferenceLinks> = HashMap::new();
        let mut stack = Vec::new();
        // Charge even empty/free slots; no work hidden in an unbounded heap scan.
        charge(&mut remaining, self.slots.len())?;
        for slot in &self.slots {
            if let Some(Node::Root(v)) = &slot.node {
                if once(&mut roots, RootLocation(v))? { push(&mut stack, &mut remaining, v, Location::Root)?; }
            }
        }
        for &v in external {
            charge(&mut remaining, 1)?; // includes duplicate external inputs
            if once(&mut roots, RootLocation(v))? { push(&mut stack, &mut remaining, v, Location::Root)?; }
        }
        let mut visited_values = 0usize;
        while let Some((v, loc)) = stack.pop() {
            visited_values += 1;
            if let Value::Array(a) = v {
                if once(&mut tables, a.table_identity())? {
                    // Count logical positions per table, even when two tables
                    // share a physical segment. Child tables are visited once.
                    for i in 0..a.len() {
                        push(&mut stack, &mut remaining, a.value_at(i).ok_or(HeapError::WrongKind)?, Location::Element)?;
                    }
                }
            }
            if let Some((id, node)) = self.typed_node(v)? {
                if let Value::Reference(reference) = v {
                    if !links.contains_key(reference) {
                        links.try_reserve(1).map_err(|_| HeapError::Allocation)?;
                    }
                    let count = links.entry(*reference).or_default();
                    match loc {
                        Location::Root => count.roots += 1,
                        Location::Property => count.properties += 1,
                        Location::Capture => count.captures += 1,
                        Location::Element => count.elements += 1,
                        Location::Payload => count.payloads += 1,
                    }
                }
                // Count incoming occurrences before deduplicating outgoing edges.
                if once(&mut nodes, id)? {
                    match node {
                        Node::Object { fields, .. } => for (_, value) in fields {
                            push(&mut stack, &mut remaining, value, Location::Property)?;
                        },
                        // A Closure owns its captured slots. Traverse them once per
                        // reachable environment; aliases of the same Closure do
                        // not multiply its outgoing links. These are not PHP
                        // object properties or directly registered VM roots.
                        Node::Closure { captures, .. } => for (_, value) in captures {
                            push(&mut stack, &mut remaining, value, Location::Capture)?;
                        },
                        Node::Reference(cell) => push(&mut stack, &mut remaining, &cell.payload, Location::Payload)?,
                        // Throwable causes are private edges to other
                        // Throwables. None of these edges is a reference cell.
                        Node::Throwable(_) => {},
                        Node::Root(_) => return Err(HeapError::WrongKind),
                    }
                }
            }
        }
        Ok(Scan { report: ReferenceTopology { links, distinct_tables: tables.len(), visited_values, work_used: budget - remaining }, tables, remaining })
    }
    /// Preview the Zend duplication rule on direct reference entries of a
    /// reachable source table. Single reachable link is only a candidate:
    /// deferred garbage and VM temporaries are not reconciled here. No copy is
    /// performed; None means source not reached. The same budget covers scan
    /// and preview, and no partially computed result escapes on error.
    pub fn preview_array_reference_copy<'a>(&'a self, source: &'a PhpArray, external: &[&'a Value], max_work: usize) -> Result<Option<ReferenceCopyPreview>, HeapError> {
        let mut scan = self.scan_reference_topology(external, max_work)?;
        if !scan.tables.contains(&source.table_identity()) { return Ok(None); }
        let mut entries = Vec::new();
        for i in 0..source.len() {
            charge(&mut scan.remaining, 1)?;
            if let Some(Value::Reference(id)) = source.value_at(i) {
                let count = scan.report.links(*id).ok_or(HeapError::WrongKind)?.total();
                let handle = Value::Reference(*id);
                let payload = self.dereference(&handle)?;
                let action = if matches!(payload, Value::Array(a) if a.shares_storage(source)) {
                    ReferenceCopyAction::PreserveDirectSelf
                } else if count > 1 {
                    ReferenceCopyAction::PreserveMultiple
                } else {
                    ReferenceCopyAction::SingleReachableLinkCandidate
                };
                entries.try_reserve(1).map_err(|_| HeapError::Allocation)?;
                entries.push((i, action));
            }
        }
        Ok(Some(ReferenceCopyPreview { entries, work_used: max_work.min(self.limits.work) - scan.remaining }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ArrayKey, ByteString};
    fn heap() -> Heap { Heap::new(64, 8, 4096) }
    fn key() -> ByteString { ByteString::from_bytes(b"x", 8).unwrap() }
    fn array(segmented: bool, id: ReferenceId) -> PhpArray {
        let mut a = if segmented { PhpArray::new_segmented(512) } else { PhpArray::new(512) };
        a.append(Value::Reference(id)).unwrap();
        a
    }
    fn as_array(v: &Value) -> &PhpArray {
        let Value::Array(a) = v else { panic!("array expected") }; a
    }
    fn action(h: &Heap, v: &Value, external: &[&Value]) -> ReferenceCopyAction {
        h.preview_array_reference_copy(as_array(v), external, 4096).unwrap().unwrap().entries[0].1
    }
    #[test]
    fn root_locations_are_distinct_not_handle_copies() {
        let mut h = heap();
        let a = h.root(&Value::Int(10)).unwrap();
        let b = h.root(&Value::Null).unwrap();
        h.bind_alias(b, a).unwrap();
        let Value::Reference(id) = h.raw_root(a).unwrap() else { panic!("ref expected") };
        let id = *id;
        let v = Value::Reference(id);
        let report = h.reference_topology(&[&v, &v, h.raw_root(a).unwrap()], 4096).unwrap();
        assert_eq!(report.links(id).unwrap().roots(), 3);
        h.remove_root(b).unwrap();
        assert_eq!(h.reference_topology(&[], 4096).unwrap().links(id).unwrap().total(), 1);
    }
    #[test]
    fn external_alias_changes_copy_preview() {
        for segmented in [false, true] {
            let mut h = heap(); let id = h.reference_for(&Value::Int(10)).unwrap();
            let a = Value::Array(array(segmented, id)); let b = a.share(); let r = Value::Reference(id);
            assert_eq!(action(&h, &a, &[&a, &b, &r]), ReferenceCopyAction::PreserveMultiple);
            assert_eq!(action(&h, &a, &[&a, &b]), ReferenceCopyAction::SingleReachableLinkCandidate);
            let report = h.reference_topology(&[&a, &b], 4096).unwrap();
            assert_eq!((report.distinct_tables, report.links(id).unwrap().elements()), (1, 1));
        }
    }
    #[test]
    fn separate_logical_tables_count_even_shared_physical_segment() {
        for segmented in [false, true] {
            let mut h = heap(); let id = h.reference_for(&Value::Int(10)).unwrap();
            let a = array(segmented, id); let b = a.duplicate_table().unwrap();
            assert!(!a.shares_storage(&b));
            if segmented { assert_eq!(a.shared_segments(&b), Some(1)); }
            let a = Value::Array(a); let b = Value::Array(b);
            let report = h.reference_topology(&[&a, &b], 4096).unwrap();
            assert_eq!((report.distinct_tables, report.links(id).unwrap().elements()), (2, 2));
            assert_eq!(action(&h, &a, &[&a, &b]), ReferenceCopyAction::PreserveMultiple);
        }
    }
    #[test]
    fn shared_nested_child_is_counted_once() {
        let mut h = heap(); let id = h.reference_for(&Value::Int(10)).unwrap();
        let child = Value::Array(array(true, id));
        let mut a = PhpArray::new(8); a.append(child.share()).unwrap(); a.append(child).unwrap();
        let a = Value::Array(a); let b = a.share();
        let report = h.reference_topology(&[&a, &b], 4096).unwrap();
        assert_eq!((report.distinct_tables, report.links(id).unwrap().elements()), (2, 1));
    }
    #[test]
    fn multiple_positions_and_mixed_order() {
        let mut h = heap(); let id = h.reference_for(&Value::Int(10)).unwrap();
        let mut a = array(true, id); a.set(ArrayKey::bytes(b"named"), Value::Reference(id)).unwrap();
        let a = Value::Array(a);
        let plan = h.preview_array_reference_copy(as_array(&a), &[&a], 4096).unwrap().unwrap();
        assert_eq!(plan.entries, vec![(0, ReferenceCopyAction::PreserveMultiple), (1, ReferenceCopyAction::PreserveMultiple)]);
    }
    #[test]
    fn object_fields_are_not_multiplied_by_object_aliases() {
        let mut h = heap(); let id = h.reference_for(&Value::Int(10)).unwrap(); let obj = h.object().unwrap();
        h.bind_property(obj, &key(), id).unwrap();
        let a = Value::Object(obj); let b = a.share();
        let report = h.reference_topology(&[&a, &b], 4096).unwrap();
        assert_eq!(report.links(id).unwrap().properties(), 1);
        let c = Value::Array(array(false, id));
        assert_eq!(action(&h, &c, &[&a, &b, &c]), ReferenceCopyAction::PreserveMultiple);
    }
    #[test]
    fn closure_capture_links_are_owned_once_and_distinct_from_properties() {
        let mut h = heap();
        let id = h.reference_for(&Value::Int(5)).unwrap();
        let closure = h.create_closure(3, vec![(0, Value::Reference(id))]).unwrap();
        let v = Value::Object(closure);
        let report = h.reference_topology(&[&v, &v], 4096).unwrap();
        let links = report.links(id).unwrap();
        assert_eq!(links.roots(), 0);
        assert_eq!(links.properties(), 0);
        assert_eq!(links.captures(), 1);
        assert_eq!(links.elements(), 0);
        assert_eq!(links.payloads(), 0);
        assert_eq!(links.total(), 1);
        let used = report.work_used;
        assert!(matches!(h.reference_topology(&[&v, &v], used - 1), Err(HeapError::WorkLimit)));
        // A physically live but unreachable Closure is not a strong root.
        assert!(h.reference_topology(&[], 4096).unwrap().links(id).is_none());
    }

    #[test]
    fn nested_closure_captures_keep_array_copy_preview_conservative() {
        for segmented in [false, true] {
            let mut h = heap();
            let id = h.reference_for(&Value::Int(7)).unwrap();
            let inner = h.create_closure(1, vec![(0, Value::Reference(id))]).unwrap();
            let outer = h.create_closure(2, vec![(0, Value::Object(inner))]).unwrap();
            let strong = h.root(&Value::Object(outer)).unwrap();
            let report = h.reference_topology(&[], 4096).unwrap();
            let links = report.links(id).unwrap();
            assert_eq!(links.captures(), 1);
            assert_eq!(links.total(), 1);
            let a = Value::Array(array(segmented, id));
            assert_eq!(action(&h, &a, &[&a]), ReferenceCopyAction::PreserveMultiple);
            h.remove_root(strong).unwrap();
            assert!(h.reference_topology(&[], 4096).unwrap().links(id).is_none());
        }
    }

    #[test]
    fn direct_self_reference_is_preserved_even_with_one_link() {
        for segmented in [false, true] {
            let mut h = heap(); let id = h.reference_for(&Value::Null).unwrap();
            let v = Value::Array(array(segmented, id));
            h.assign_reference(id, &v).unwrap();
            let report = h.reference_topology(&[&v], 4096).unwrap();
            assert_eq!(report.links(id).unwrap().total(), 1);
            assert_eq!(action(&h, &v, &[&v]), ReferenceCopyAction::PreserveDirectSelf);
        }
    }
    #[test]
    fn unreachable_nodes_are_not_a_php_refcount() {
        let mut h = heap(); let id = h.reference_for(&Value::Int(10)).unwrap(); let obj = h.object().unwrap();
        h.bind_property(obj, &key(), id).unwrap();
        let v = Value::Array(array(false, id));
        assert_eq!(action(&h, &v, &[&v]), ReferenceCopyAction::SingleReachableLinkCandidate);
        assert!(h.is_live(obj)); // scan is not GC; the property still physically exists
        assert!(h.reference_topology(&[], 4096).unwrap().links(id).is_none());
        assert!(h.preview_array_reference_copy(as_array(&v), &[], 4096).unwrap().is_none());
    }
    #[test]
    fn stale_and_cross_heap_handles_rejected() {
        let mut h = heap(); let id = h.reference_for(&Value::Int(10)).unwrap();
        let v = Value::Array(array(false, id)); let other = heap();
        assert!(matches!(other.reference_topology(&[&v], 4096), Err(HeapError::Stale)));
        h.collect().unwrap();
        assert!(matches!(h.reference_topology(&[&v], 4096), Err(HeapError::Stale)));
    }
    #[test]
    fn combined_budget_includes_heap_scan_and_preview() {
        let mut h = heap(); let id = h.reference_for(&Value::Int(10)).unwrap();
        let v = Value::Array(array(false, id));
        let report = h.reference_topology(&[&v], 4096).unwrap();
        assert_eq!(report.work_used, 5); // heap slot + external occurrence + array + element + payload
        assert!(matches!(h.reference_topology(&[&v], 4), Err(HeapError::WorkLimit)));
        assert!(matches!(h.preview_array_reference_copy(as_array(&v), &[&v], 5), Err(HeapError::WorkLimit)));
        assert_eq!(h.preview_array_reference_copy(as_array(&v), &[&v], 6).unwrap().unwrap().work_used, 6);
        assert_eq!(h.live_slots(), 1);
    }
    #[test]
    fn repeated_external_inputs_are_charged() {
        let h = Heap::new(8, 4, 4); let v = Value::Null;
        assert!(matches!(h.reference_topology(&[&v, &v, &v, &v], 4096), Err(HeapError::WorkLimit)));
        assert_eq!(h.reference_topology(&[&v, &v, &v], 4096).unwrap().work_used, 4);
    }
    #[test]
    fn no_finalizer_or_gc_side_effect() {
        let mut h = heap(); let obj = h.object().unwrap(); h.register_finalizer(obj).unwrap();
        assert_eq!(h.reference_topology(&[], 4096).unwrap().distinct_references(), 0);
        assert!(h.is_live(obj));
        assert!(matches!(h.collect_step().unwrap(), super::super::CollectionStep::Finalize(id) if id == obj));
    }
}
