//! Explicit registered-owner storage domain, NOT general PHP COW.
//! Raw handles are not semantic owners. Only the proven flat-scalar VM domain may count registers.
use super::{Heap, HeapError, ReferenceId};
use crate::{ArrayKey, DataError, PhpArray, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegisteredCowError {
    Heap(HeapError), Data(DataError), UntrackedElement, AmbiguousRegisterLifetime,
}
impl From<HeapError> for RegisteredCowError { fn from(e: HeapError) -> Self { Self::Heap(e) } }
impl From<DataError> for RegisteredCowError { fn from(e: DataError) -> Self { Self::Data(e) } }
fn charge(left: &mut usize, amount: usize) -> Result<(), RegisteredCowError> {
    *left = left.checked_sub(amount).ok_or(HeapError::WorkLimit)?; Ok(())
}
fn scalar(v: &Value) -> bool {
    matches!(v, Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::Bytes(_))
}
impl Heap {
    fn checked_element(&self, table: &PhpArray, key: &ArrayKey, value: &Value, vm: bool) -> Result<Option<ReferenceId>, RegisteredCowError> {
        match (value, table.registered_element(key)) {
            (Value::Reference(id), Some(registered)) if *id == registered => {
                let direct = self.direct_reference_links(*id)?;
                if !vm && direct.registers() != 0 { return Err(RegisteredCowError::AmbiguousRegisterLifetime); }
                Ok(Some(*id))
            },
            (Value::Reference(_), _) | (_, Some(_)) => Err(RegisteredCowError::UntrackedElement),
            _ => Ok(None),
        }
    }
    /// Duplicate a logical table using Zend's one-link rule **in the explicitly
    /// registered-owner domain only**. The caller must not treat raw handles,
    /// scratch tables or unregistered aliases elsewhere as semantic owners.
    /// All retained registered tables and properties count, including garbage.
    /// Reject raw direct entries and any referenced cell with live VM registers.
    /// No recursive normalization, GC, callbacks or mutation of source/payloads.
    /// Not a proof of full PHP reference counts; the VM uses a separate internal entry.
    /// max_work is a per-call logical estimate, not a global allocator budget.
    pub fn duplicate_registered_table(&self, source: &PhpArray, max_work: usize) -> Result<PhpArray, RegisteredCowError> {
        let mut left = max_work.min(self.limits.work);
        self.duplicate_registered_table_impl(source,&mut left,false)
    }
    // Internal only: compiler + instruction verifier establish that each register
    // binding is a named scalar location or a prepared call argument/parameter,
    // and every array owner is semantic, including by-value parameters.
    pub(crate) fn duplicate_flat_vm_table(&self, source: &PhpArray, remaining: &mut usize) -> Result<PhpArray, RegisteredCowError> {
        let start=(*remaining).min(self.limits.work);
        let mut left=start;
        let result=self.duplicate_registered_table_impl(source,&mut left,true);
        *remaining-=start-left;
        result
    }
    fn duplicate_registered_table_impl(&self, source:&PhpArray, left:&mut usize, vm:bool)->Result<PhpArray,RegisteredCowError>{
        let (link_count, link_capacity) = source.registered_link_layout();
        charge(left, 1)?;
        charge(left, source.len().checked_mul(4).ok_or(HeapError::WorkLimit)?)?;
        charge(left, link_capacity)?;
        let mut first = None;
        let mut replacements = Vec::new();
        let mut seen = 0usize;
        // Decide BEFORE duplicating any token. Copying first changes counts.
        for pos in 0..source.len() {
            let (key, value) = source.entry(pos).ok_or(HeapError::WrongKind)?;
            charge(left, key.as_bytes().map_or(0, |b| b.len()).checked_mul(8).ok_or(HeapError::WorkLimit)?)?;
            let Some(id) = self.checked_element(source, &key, value, vm)? else { continue; };
            seen += 1;
            let direct = self.direct_reference_links(id)?.total();
            let table_count = self.tracked_table_element_links(id)?;
            if table_count == 0 { return Err(RegisteredCowError::UntrackedElement); }
            let count = direct.checked_add(u64::try_from(table_count).map_err(|_| HeapError::Limit)?).ok_or(HeapError::Limit)?;
            let payload = self.dereference(value)?;
            if matches!(payload, Value::Reference(_) | Value::Undefined) { return Err(HeapError::WrongKind.into()); }
            let direct_self = matches!(payload, Value::Array(a) if a.shares_storage(source));
            if count == 1 && !direct_self {
                // A segmented replace may copy one 256-value block. Charge
                // conservatively for each collapse, even in the same block.
                charge(left, if source.segment_count().is_some() { 256 } else { 1 })?;
                if first.is_none(){first=Some((key,payload.share()));}
                else{replacements.try_reserve(1).map_err(|_| HeapError::Allocation)?;replacements.push((key,payload.share()));}
            }
        }
        if seen != link_count { return Err(RegisteredCowError::UntrackedElement); }
        // The existing storage copy preserves order, next key, representation
        // and metadata. Transient copied tokens are rolled back on any error.
        let mut copy = source.duplicate_table()?;
        for (key, payload) in first.into_iter().chain(replacements) {
            let _ = copy.set(key, payload).map_err(|(e, _)| e)?;
        }
        Ok(copy)
    }
    /// Existing-key scalar assignment in the registered-owner domain above.
    /// Physical table sharing triggers the explicit semantic duplication;
    /// a retained reference is written through, not replaced. No insertion,
    /// nested paths, user code, or PHP VM integration. On failure no new table
    /// is published. Source and RHS must be from this explicit storage domain.
    pub fn assign_registered_scalar(&mut self, table: &mut PhpArray, key: &ArrayKey, rhs: &Value, max_work: usize) -> Result<(), RegisteredCowError> {
        if !scalar(rhs) { return Err(DataError::InvalidValue.into()); }
        let mut left = max_work.min(self.limits.work);
        charge(&mut left, 1)?;
        charge(&mut left, key.as_bytes().map_or(0, |b| b.len()).checked_mul(8).ok_or(HeapError::WorkLimit)?)?;
        // Charge one block replacement conservatively, including exclusive
        // directories with physically shared blocks.
        charge(&mut left, if table.segment_count().is_some() { 256 } else { 1 })?;
        let old = table.get(key).ok_or(DataError::OutOfBounds)?;
        let _ = self.checked_element(table, key, old, false)?;
        if table.unique_table() {
            return self.assign_registered_scalar_unique(table, key, rhs);
        }
        let mut next = self.duplicate_registered_table(table, left)?;
        self.assign_registered_scalar_unique(&mut next, key, rhs)?;
        *table = next;
        Ok(())
    }
    fn assign_registered_scalar_unique(&mut self, table: &mut PhpArray, key: &ArrayKey, rhs: &Value) -> Result<(), RegisteredCowError> {
        let old = table.get(key).ok_or(DataError::OutOfBounds)?;
        if let Some(id) = self.checked_element(table, key, old, false)? {
            self.assign_reference(id, rhs)?;
        } else {
            let _ = table.set(key.clone(), rhs.share()).map_err(|(e, _)| e)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ByteString, RootId};
    use crate::lifecycle::direct_links::BindingKind;
    fn heap() -> Heap { Heap::new(128, 8, 65536) }
    fn array(segmented: bool) -> PhpArray { if segmented { PhpArray::new_segmented(600) } else { PhpArray::new(600) } }
    fn key(n: i64) -> ArrayKey { ArrayKey::int(n) }
    fn name(n: &[u8]) -> ByteString { ByteString::from_bytes(n,64).unwrap() }
    fn count(h: &Heap, id: ReferenceId) -> usize { h.tracked_table_element_links(id).unwrap() }
    fn root(h: &mut Heap,id:ReferenceId) -> RootId { h.root(&Value::Reference(id)).unwrap() }
    fn linked(h:&mut Heap,segmented:bool) -> (PhpArray,ReferenceId) {
        let id=h.reference_for(&Value::Int(10)).unwrap(); let mut a=array(segmented);
        h.bind_table_element(&mut a,key(0),id).unwrap(); (a,id)
    }
    fn int(h:&Heap,a:&PhpArray,k:&ArrayKey)->i64 {
        match h.dereference(a.get(k).unwrap()).unwrap() { Value::Int(n)=>*n,_=>panic!("integer") }
    }
    #[test]
    fn unique_link_collapses_before_copy() {
        for segmented in [false,true] {
            let mut h=heap(); let (a,id)=linked(&mut h,segmented); let mut b=a.share();
            h.assign_registered_scalar(&mut b,&key(0),&Value::Int(20),4096).unwrap();
            assert!(!a.shares_storage(&b)); assert_eq!(count(&h,id),1);
            assert!(matches!(b.get(&key(0)),Some(Value::Int(20)))); assert_eq!(int(&h,&a,&key(0)),10);
        }
    }
    #[test]
    fn live_root_preserves_and_write_through() {
        for segmented in [false,true] {
            let mut h=heap(); let (a,id)=linked(&mut h,segmented); let r=root(&mut h,id); let mut b=a.share();
            h.assign_registered_scalar(&mut b,&key(0),&Value::Int(20),4096).unwrap();
            assert_eq!(count(&h,id),2); assert_eq!(int(&h,&a,&key(0)),20);
            assert!(matches!(h.read_root(r).unwrap(),Value::Int(20)));
            h.remove_root(r).unwrap(); drop(b); assert_eq!(count(&h,id),1);
        }
    }
    #[test]
    fn exclusive_reference_written_without_detaching() {
        let mut h=heap(); let (mut a,id)=linked(&mut h,true);
        h.assign_registered_scalar(&mut a,&key(0),&Value::Int(21),4096).unwrap();
        assert!(matches!(a.get(&key(0)),Some(Value::Reference(r)) if *r==id)); assert_eq!(int(&h,&a,&key(0)),21);
        assert_eq!(count(&h,id),1);
    }
    #[test]
    fn collapse_all_unique_entries_not_just_target() {
        for segmented in [false,true] {
            let mut h=heap(); let (mut a,id)=linked(&mut h,segmented); let second=h.reference_for(&Value::Int(30)).unwrap();
            h.bind_table_element(&mut a,key(1),second).unwrap(); a.append(Value::Int(0)).unwrap();
            let mut b=a.share(); h.assign_registered_scalar(&mut b,&key(2),&Value::Int(4),4096).unwrap();
            assert!(matches!(b.get(&key(0)),Some(Value::Int(10)))); assert!(matches!(b.get(&key(1)),Some(Value::Int(30))));
            assert_eq!((count(&h,id),count(&h,second)),(1,1));
        }
    }
    #[test]
    fn same_reference_two_locations_remains_shared() {
        let mut h=heap(); let (mut a,id)=linked(&mut h,false); h.bind_table_element(&mut a,key(1),id).unwrap();
        let b=h.duplicate_registered_table(&a,4096).unwrap(); assert_eq!(count(&h,id),4);
        assert!(matches!(b.get(&key(1)),Some(Value::Reference(r)) if *r==id)); drop(b); assert_eq!(count(&h,id),2);
    }
    #[test]
    fn self_reference_exception() {
        for segmented in [false,true] {
            let mut h=heap(); let (a,id)=linked(&mut h,segmented);
            h.assign_reference(id,&Value::Array(a.share())).unwrap();
            let b=h.duplicate_registered_table(&a,4096).unwrap(); assert_eq!(count(&h,id),2);
            assert!(matches!(b.get(&key(0)),Some(Value::Reference(r)) if *r==id));
            assert!(matches!(h.dereference(b.get(&key(0)).unwrap()).unwrap(),Value::Array(x) if x.shares_storage(&a)));
        }
    }
    #[test]
    fn different_array_payload_collapses_shallowly() {
        let mut h=heap(); let (a,id)=linked(&mut h,false); let mut payload=array(false); payload.append(Value::Int(9)).unwrap();
        h.assign_reference(id,&Value::Array(payload.share())).unwrap(); let b=h.duplicate_registered_table(&a,4096).unwrap();
        assert!(matches!(b.get(&key(0)),Some(Value::Array(x)) if x.shares_storage(&payload))); assert_eq!(count(&h,id),1);
    }
    #[test]
    fn segmented_only_touched_block_detaches() {
        let mut h=heap(); let (mut a,id)=linked(&mut h,true);
        for _ in 1..257 {a.append(Value::Int(0)).unwrap();}
        let b=h.duplicate_registered_table(&a,4096).unwrap();
        assert_eq!(a.shared_segments(&b),Some(1)); assert_eq!(count(&h,id),1);
    }
    #[test]
    fn mixed_order_binary_key_and_next_history() {
        let mut h=heap(); let (mut a,id)=linked(&mut h,false); let k=ArrayKey::bytes(b"a\0b");
        h.bind_table_element(&mut a,k.clone(),id).unwrap(); a.set(key(100),Value::Int(0)).unwrap(); a.remove(&key(100)).unwrap();
        a.remove(&key(0)).unwrap(); let mut b=h.duplicate_registered_table(&a,4096).unwrap();
        assert_eq!(b.entry(0).unwrap().0,k); assert!(matches!(b.get(&k),Some(Value::Int(10))));
        assert_eq!(b.append(Value::Int(2)).unwrap(),101); assert_eq!(count(&h,id),1);
    }
    #[test]
    fn retained_object_links_until_gc() {
        let mut h=heap(); let (a,id)=linked(&mut h,false); let keep=h.root(&Value::Array(a.share())).unwrap();
        let o=h.object().unwrap(); h.bind_property(o,&name(b"ref"),id).unwrap(); h.set_property(o,&name(b"self"),&Value::Object(o)).unwrap();
        let b=h.duplicate_registered_table(&a,4096).unwrap(); assert_eq!(count(&h,id),2); drop(b);
        h.collect().unwrap(); assert!(!h.is_live(o));
        let b=h.duplicate_registered_table(&a,4096).unwrap(); assert!(matches!(b.get(&key(0)),Some(Value::Int(10))));
        h.remove_root(keep).unwrap();
    }
    #[test]
    fn raw_entry_and_ambiguous_vm_register_rejected() {
        let mut h=heap(); let (mut a,id)=linked(&mut h,false); a.set(key(1),Value::Reference(id)).unwrap();
        assert_eq!(h.duplicate_registered_table(&a,4096).unwrap_err(),RegisteredCowError::UntrackedElement);
        a.remove(&key(1)).unwrap(); h.transition_direct_link(BindingKind::Register,None,Some(id)).unwrap();
        assert_eq!(h.duplicate_registered_table(&a,4096).unwrap_err(),RegisteredCowError::AmbiguousRegisterLifetime);
        assert_eq!(count(&h,id),1); h.transition_direct_link(BindingKind::Register,Some(id),None).unwrap();
    }
    #[test]
    fn budget_and_failed_scalar_assignment_preserve_source() {
        let mut h=heap(); let (a,id)=linked(&mut h,true); let mut b=a.share();
        assert_eq!(h.assign_registered_scalar(&mut b,&key(0),&Value::Int(20),1),Err(RegisteredCowError::Heap(HeapError::WorkLimit)));
        assert!(b.shares_storage(&a)); assert_eq!(count(&h,id),1); assert_eq!(int(&h,&a,&key(0)),10);
        assert_eq!(h.assign_registered_scalar(&mut b,&key(1),&Value::Int(20),4096),Err(RegisteredCowError::Data(DataError::OutOfBounds)));
        assert_eq!(h.assign_registered_scalar(&mut b,&key(0),&Value::Array(array(false)),4096),Err(RegisteredCowError::Data(DataError::InvalidValue)));
        assert!(b.shares_storage(&a));
    }
    #[test]
    fn stale_reference_rejected() {
        let mut h=heap(); let (a,id)=linked(&mut h,false); h.collect().unwrap();
        assert_eq!(h.duplicate_registered_table(&a,4096).unwrap_err(),RegisteredCowError::Heap(HeapError::Stale));
        assert_eq!(h.tracked_table_element_links(id),Err(HeapError::Stale));
    }
}
