//! Two-dimensional element references, deliberately smaller than general PHP.
//! Parent N contains only ordinary flat arrays, no registered direct element
//! links; at most 256 entries, hence at most ONE segmented block. Child A has
//! scalar payloads or registered scalar cells, at most 1024 entries. The N
//! invariant is inductive: a literal builder is exclusive; whole-value copies
//! share the same logical directory; on a split we detach its only block
//! before touching the child. No other instruction can mutate an N parent.
//! Consequently a unique N directory has a private block in this domain.
//! Multi-block parents require a physical interface from C02, not a guess
//! based on directory Rc or a synthetic child owner.
use super::{charge,charge_units,prepare,existing_reference,Error};
use crate::{ArrayKey, Heap, PhpArray, PackedValues, ReferenceId, Value};
use crate::execution::{array_key,scalar};

pub(in crate::execution) const CHILD_LIMIT:usize=1024;
const PARENT_LIMIT:usize=256;
const KEY_LIMIT:usize=256;
const BLOCK:usize=256;
const WORK_BASE:usize=32;
// Logical upper allowance for structural work of a container created with
// CHILD_LIMIT (including growth, promotion, index rebuilding and ledger
// insertion). NOT an allocator-byte bound, nor a worst-case HashMap CPU bound.
const STRUCTURAL_WORK:usize=8*CHILD_LIMIT;

pub(in crate::execution) fn key(v:&Value,remaining:&mut usize)->Result<ArrayKey,Error>{
    let n=if let Value::Bytes(b)=v{b.len()}else{0};
    if n>KEY_LIMIT{return Err(Error::ResourceLimit);}
    charge_units(remaining,n.checked_mul(8).and_then(|v|v.checked_add(1)).ok_or(Error::ResourceLimit)?)?;
    array_key(v)
}
pub(in crate::execution) fn root(slots:&mut PackedValues,index:usize)->Result<&mut PhpArray,Error>{
    match slots.get_mut(index).ok_or(Error::InvalidSlot)?{
        Value::Array(a)=>Ok(a),_=>Err(Error::InvalidProgram),
    }
}
fn check_key(k:&ArrayKey)->Result<usize,Error>{
    let n=k.as_bytes().map_or(0,|b|b.len());
    if n>KEY_LIMIT{return Err(Error::ResourceLimit);}
    n.checked_mul(8).ok_or(Error::ResourceLimit)
}
fn geometry(a:&PhpArray,parent:bool)->Result<(),Error>{
    let max=if parent{PARENT_LIMIT}else{CHILD_LIMIT};
    if a.len()>max||a.segment_count().is_some_and(|n|n>max/BLOCK){return Err(Error::ResourceLimit);}
    if parent&&a.registered_link_layout()!=(0,0){return Err(Error::InvalidProgram);}
    Ok(())
}
// Additional conservative charge, not a replacement of historical flat-COW
// charges. Covers the table scan, logical slots/directories/blocks, actual
// ledger capacity and key bytes. A structural operation also pays the full
// bounded-container allowance, even when no promotion or reserve is needed.
// Nothing here uses len alone as the ledger-capacity bound. The new domain
// creates all tables with CHILD_LIMIT; std may overallocate as in R4.
fn table_work(a:&PhpArray,parent:bool,structural:bool,remaining:&mut usize)->Result<(),Error>{
    geometry(a,parent)?;
    let (links,cap)=a.registered_link_layout();
    if links>a.len(){return Err(Error::InvalidProgram);}
    let blocks=a.segment_count().unwrap_or(0);
    let units=WORK_BASE.checked_add(a.len().checked_mul(8).ok_or(Error::ResourceLimit)?)
        .and_then(|v|v.checked_add(cap.checked_mul(8)?))
        .and_then(|v|v.checked_add(blocks.checked_mul(BLOCK+4)?))
        .and_then(|v|v.checked_add(if structural{STRUCTURAL_WORK}else{0})).ok_or(Error::ResourceLimit)?;
    charge_units(remaining,units)?;
    for pos in 0..a.len(){
        let (k,v)=a.entry(pos).ok_or(Error::InvalidProgram)?;
        charge_units(remaining,check_key(&k)?)?;
        if parent {
            if !matches!(v,Value::Array(_)){return Err(Error::InvalidProgram);}
        }else if !scalar(v)&&!matches!(v,Value::Reference(_)){return Err(Error::InvalidProgram);}
    }
    Ok(())
}
fn terminal_work(key:Option<&ArrayKey>,remaining:&mut usize)->Result<(),Error>{
    charge_units(remaining,match key{Some(k)=>check_key(k)?.checked_add(1).ok_or(Error::ResourceLimit)?,None=>1})
}
fn child<'a>(a:&'a PhpArray,parent:&ArrayKey)->Result<&'a PhpArray,Error>{
    match a.get(parent){Some(Value::Array(child))=>Ok(child),None=>Err(Error::MissingArrayKey),_=>Err(Error::InvalidProgram)}
}
// The verifier proves an N builder starts empty and cannot be a root cell.
// In source, an anonymous child must be cleared immediately after insertion.
// Existing named child owners are real PHP value copies. No COW on the child
// merely to insert it. A shared parent builder is rejected, never detached
// with an unproved block topology.
pub(in crate::execution) fn insert(a:&mut PhpArray,k:Option<ArrayKey>,child:PhpArray,remaining:&mut usize)->Result<(),Error>{
    if !a.unique_table(){return Err(Error::InvalidProgram);}
    geometry(a,true)?;geometry(&child,false)?;
    if a.len()==PARENT_LIMIT && k.as_ref().is_none_or(|key|a.get(key).is_none()){return Err(Error::ResourceLimit);}
    terminal_work(k.as_ref(),remaining)?;
    table_work(a,true,true,remaining)?;
    table_work(&child,false,false,remaining)?;
    if let Some(k)=k{let _=a.set(k,Value::Array(child)).map_err(|(e,_)|e)?;}
    else{let _=a.append(Value::Array(child)).map_err(|(e,_)|e)?;}
    Ok(())
}
// Mutate only one existing ordinary ancestor. For a shared directory all
// ancestor allocations happen on a private candidate. set(Null) forces the
// only block private and returns the actual child owner; that owner (not an
// extra scratch share) is passed to the historical child COW. For a unique
// directory the existing block is already private by the N invariant.
// Restoration is an existing-key overwrite in an exclusive block/directory,
// no ledger, no promotion, no new entry, flat child depth <= 1. There is no
// GC/callback while the ancestor contains the temporary Null.
fn edit_private<T>(heap:&mut Heap,a:&mut PhpArray,parent:&ArrayKey,remaining:&mut usize,
    op:impl FnOnce(&mut Heap,&mut PhpArray,&mut usize)->Result<T,Error>)->Result<T,Error>{
    let old=a.set(parent.clone(),Value::Null).map_err(|(e,_)|e)?;
    let Some(Value::Array(mut child))=old else{return Err(Error::InvalidProgram);};
    let result=op(heap,&mut child,remaining);
    let _=a.set(parent.clone(),Value::Array(child)).map_err(|(e,_)|e)?;
    result
}
fn edit<T>(heap:&mut Heap,a:&mut PhpArray,parent:&ArrayKey,key:Option<&ArrayKey>,structural:bool,remaining:&mut usize,
    op:impl FnOnce(&mut Heap,&mut PhpArray,&mut usize)->Result<T,Error>)->Result<T,Error>{
    terminal_work(Some(parent),remaining)?;
    terminal_work(key,remaining)?;
    table_work(a,true,false,remaining)?;
    let c=child(a,parent)?;
    table_work(c,false,structural,remaining)?;
    if a.unique_table(){return edit_private(heap,a,parent,remaining,op);}
    let mut candidate=a.duplicate_table()?;
    let result=edit_private(heap,&mut candidate,parent,remaining,op)?;
    *a=candidate;
    Ok(result)
}
pub(in crate::execution) fn get(heap:&Heap,a:&PhpArray,parent:&ArrayKey,k:&ArrayKey,quiet:bool,remaining:&mut usize)->Result<Value,Error>{
    geometry(a,true)?;
    terminal_work(Some(parent),remaining)?;terminal_work(Some(k),remaining)?;
    let c=match child(a,parent){Ok(c)=>c,Err(Error::MissingArrayKey) if quiet=>return Ok(Value::Null),Err(e)=>return Err(e)};
    geometry(c,false)?;
    let Some(raw)=c.get(k) else{return if quiet{Ok(Value::Null)}else{Err(Error::MissingArrayKey)};};
    let _=existing_reference(c,k)?;
    let v=heap.dereference(raw)?;
    if !scalar(v){return Err(Error::UnsupportedValue);}
    Ok(v.share())
}
pub(in crate::execution) fn bind(heap:&mut Heap,a:&mut PhpArray,parent:&ArrayKey,k:ArrayKey,remaining:&mut usize)->Result<ReferenceId,Error>{
    edit(heap,a,parent,Some(&k),true,remaining,|h,c,left|super::bind(h,c,k.clone(),left))
}
pub(in crate::execution) fn bind_to(heap:&mut Heap,a:&mut PhpArray,parent:&ArrayKey,k:ArrayKey,id:ReferenceId,remaining:&mut usize)->Result<(),Error>{
    edit(heap,a,parent,Some(&k),true,remaining,|h,c,left|super::bind_to(h,c,k.clone(),id,left))
}
pub(in crate::execution) fn assign(heap:&mut Heap,a:&mut PhpArray,parent:&ArrayKey,k:Option<ArrayKey>,v:Value,remaining:&mut usize)->Result<(),Error>{
    if !scalar(&v){return Err(Error::UnsupportedValue);}
    // No R4 32-unit discount for nested paths. The full old charge and
    // registered-COW plan are paid after the new ancestor/child preflight.
    edit(heap,a,parent,k.as_ref(),true,remaining,|h,c,left|{
        charge(left,k.as_ref(),c)?;
        let mut next=prepare(h,c,left,false)?;
        let target=match &mut next{Some(t)=>t,None=>&mut *c};
        if let Some(key)=k.as_ref(){
            if let Some(id)=existing_reference(target,key)?{h.assign_reference(id,&v)?;}
            else{let _=target.set(key.clone(),v).map_err(|(e,_)|e)?;}
        }else{let _=target.append(v).map_err(|(e,_)|e)?;}
        if let Some(t)=next{*c=t;}
        Ok(())
    })
}
pub(in crate::execution) fn unset(heap:&mut Heap,a:&mut PhpArray,parent:&ArrayKey,k:&ArrayKey,remaining:&mut usize)->Result<(),Error>{
    edit(heap,a,parent,Some(k),true,remaining,|h,c,left|super::unset(h,c,k,left))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn table(seg:bool)->PhpArray{if seg{PhpArray::new_segmented(CHILD_LIMIT)}else{PhpArray::new(CHILD_LIMIT)}}
    fn tree(seg:bool,n:usize)->PhpArray{
        let mut c=table(seg);for i in 0..n{c.append(Value::Int(i as i64)).unwrap();}
        let mut a=table(seg);a.append(Value::Array(c)).unwrap();a
    }
    fn key0()->ArrayKey{ArrayKey::int(0)}
    // Independent fixed geometry: 2 keys, one parent entry, one child
    // entry, zero ledger, no shared child, full historical assign charge.
    fn exact(seg:bool)->usize{2+(32+8)+(32+8)+8192+if seg{2*260+256}else{1}}
    #[test]fn exact_budget_and_rollback(){
        for seg in [false,true]{
            for delta in [0,1]{
                let mut h=Heap::new(16,4,65536);let mut a=tree(seg,1);
                let mut left=exact(seg)-delta;
                let result=assign(&mut h,&mut a,&key0(),Some(key0()),Value::Int(9),&mut left);
                assert_eq!(result,if delta==0{Ok(())}else{Err(Error::ResourceLimit)});
                assert!(matches!(child(&a,&key0()).unwrap().get(&key0()),Some(Value::Int(v)) if *v==(if delta==0{9}else{0})));
                if delta==0{assert_eq!(left,0);}
                else{assert_eq!(left,if seg{255}else{0});}
            }
        }
    }
    #[test]fn cumulative_work_does_not_reset_after_success(){
        for seg in [false,true]{
            let mut h=Heap::new(16,4,65536);let mut a=tree(seg,1);let mut left=2*exact(seg)-1;
            assign(&mut h,&mut a,&key0(),Some(key0()),Value::Int(9),&mut left).unwrap();
            assert_eq!(left,exact(seg)-1);
            assert_eq!(assign(&mut h,&mut a,&key0(),Some(key0()),Value::Int(7),&mut left),Err(Error::ResourceLimit));
            assert!(matches!(child(&a,&key0()).unwrap().get(&key0()),Some(Value::Int(9))));
        }
    }
    #[test]fn shared_parent_failed_child_cow_leaves_source_and_links(){
        for seg in [false,true]{
            let mut h=Heap::new(16,4,65536);let mut a=tree(seg,1);let mut left=65536;
            let id=bind(&mut h,&mut a,&key0(),key0(),&mut left).unwrap();let mut b=a.share();
            let cap=child(&a,&key0()).unwrap().registered_link_layout().1;
            // Pay preflight + historical charge, but not the first COW unit.
            let mut left=exact(seg)+8*cap;
            assert_eq!(assign(&mut h,&mut b,&key0(),Some(key0()),Value::Int(9),&mut left),Err(Error::Heap(crate::HeapError::WorkLimit)));
            assert!(a.shares_storage(&b));assert_eq!(h.tracked_table_element_links(id).unwrap(),1);
            assert!(matches!(h.dereference(child(&a,&key0()).unwrap().get(&key0()).unwrap()).unwrap(),Value::Int(0)));
        }
    }
    #[test]fn exclusive_parent_does_not_make_fake_child_owner(){
        for seg in [false,true]{
            let mut h=Heap::new(16,4,65536);let mut a=tree(seg,1);let mut left=65536;
            let id=bind(&mut h,&mut a,&key0(),key0(),&mut left).unwrap();
            let id2=bind(&mut h,&mut a,&key0(),key0(),&mut left).unwrap();
            assert_eq!(id,id2);assert_eq!(h.tracked_table_element_links(id).unwrap(),1);
            let mut b=a.share();let id3=bind(&mut h,&mut b,&key0(),key0(),&mut left).unwrap();
            assert_ne!(id,id3);assert_eq!(h.tracked_table_element_links(id).unwrap(),1);
            assert_eq!(h.tracked_table_element_links(id3).unwrap(),1);
        }
    }
    #[test]fn child_distant_block_keeps_registered_owner_semantics(){
        let mut h=Heap::new(16,4,65536);let mut a=tree(true,257);let mut left=65536;
        let id=bind(&mut h,&mut a,&key0(),key0(),&mut left).unwrap();
        let direct=h.root(&Value::Reference(id)).unwrap();let mut b=a.share();
        assign(&mut h,&mut b,&key0(),Some(ArrayKey::int(256)),Value::Int(9),&mut left).unwrap();
        assert_eq!(child(&a,&key0()).unwrap().shared_segments(child(&b,&key0()).unwrap()),Some(1));
        assert_eq!(h.tracked_table_element_links(id).unwrap(),2);
        h.remove_root(direct).unwrap();
        assign(&mut h,&mut b,&key0(),Some(key0()),Value::Int(7),&mut left).unwrap();
        assert!(matches!(h.dereference(child(&a,&key0()).unwrap().get(&key0()).unwrap()).unwrap(),Value::Int(7)));
    }
    #[test]fn multi_block_parent_rejected_before_mutation(){
        let mut h=Heap::new(16,4,65536);let mut a=table(true);
        for _ in 0..257{a.append(Value::Array(table(true))).unwrap();}
        let mut left=65536;assert_eq!(bind(&mut h,&mut a,&key0(),key0(),&mut left),Err(Error::ResourceLimit));
        assert_eq!(a.len(),257);assert_eq!(h.live_slots(),0);
    }
}
