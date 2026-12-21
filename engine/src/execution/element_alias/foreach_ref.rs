//! Closed foreach-by-reference and foreach-by-value over ordinary flat tables.
//! No borrowed bucket, root reference cell or persistent iterator heap object.
//! By-value retains a real table owner; by-reference has only a cursor.
//! A pre-execution proof restricts the region to scalar effects, reads of
//! the root, local control flow and checked cursor-aware edits.
use super::{I, Error, filled, charge_units, prepare, existing_reference, scalar};
use crate::{ArrayKey, ByteString, Heap, PhpArray, Value};

const ENTRY_LIMIT:usize=4096;
const KEY_LIMIT:usize=256;
const LEDGER_LIMIT:usize=16384;
const BLOCK_LIMIT:usize=ENTRY_LIMIT/256;
const START_BASE:usize=32;
const FETCH_BASE:usize=32;
const GROWTH_BASE:usize=32;

fn is_closed(i:&I)->bool{matches!(i,I::ForeachRefStart{..}|I::ForeachRefNext{..}|I::ForeachRefEnd{..}|I::ForeachValueStart{..}|I::ForeachValueNext{..}|I::ForeachValueEnd{..})}
fn jump(i:&I)->Option<usize>{match i{
    I::Jump{target}|I::JumpIfFalse{target,..}|I::ForeachNext{end:target,..}|I::ForeachRefNext{end:target,..}|I::ForeachValueNext{end:target,..}=>Some(*target),_=>None,
}}
// All regions are disjoint and syntactically verified, even in dead IR.
// Value traversal adds a second hidden slot, owning the real snapshot. Neither
// kind can expose its hidden slots, even through arguments or frame returns.
// A region has one entry, one normal cleanup, local branches and frame return.
pub(super) fn validate_regions(code:&[I],count:usize,params:usize,names:Option<&[(&[u8],usize)]>,remaining:&mut usize)->Result<Vec<Option<usize>>,Error>{
    if !code.iter().any(is_closed){return Ok(Vec::new());}
    let bytes=code.len().checked_add(count).and_then(|n|n.checked_mul(std::mem::size_of::<Option<usize>>())).ok_or(Error::ResourceLimit)?;
    if bytes.checked_add(code.len().checked_mul(count).ok_or(Error::ResourceLimit)?).ok_or(Error::ResourceLimit)? > super::MAX_STATE_BYTES{return Err(Error::ResourceLimit);}
    charge_units(remaining,code.len().checked_add(count).ok_or(Error::ResourceLimit)?)?;
    let mut region=filled(code.len(),None::<usize>)?;
    let mut owners=filled(count,None::<usize>)?;
    let mut previous_end:Option<usize>=None;
    for (pc,i) in code.iter().enumerate(){
        let (array,cursor,snapshot)=match i{
            I::ForeachRefStart{array,cursor}=>(*array,*cursor,None),
            I::ForeachValueStart{array,snapshot,cursor}=>(*array,*cursor,Some(*snapshot)),
            _=>continue,
        };
        if previous_end.is_some_and(|end|pc<=end)||array>=count||cursor>=count||cursor<params||array==cursor
            ||snapshot.is_some_and(|s|s>=count||s<params||s==array||s==cursor){return Err(Error::InvalidProgram);}
        let head=pc.checked_add(1).ok_or(Error::ResourceLimit)?;
        let (key,value,end)=match (snapshot,code.get(head)){
            (None,Some(I::ForeachRefNext{array:root,cursor:c,key,value,end})) if *root==array&&*c==cursor=>(*key,*value,*end),
            (Some(s),Some(I::ForeachValueNext{snapshot:t,cursor:c,key,value,end})) if s==*t&&*c==cursor=>(*key,*value,*end),
            _=>return Err(Error::InvalidProgram),
        };
        if value>=count||value==array||value==cursor||snapshot==Some(value)
            ||key.is_some_and(|k|k>=count||k==array||k==cursor||k==value||snapshot==Some(k))
            ||end<=head+1||!matches!(code.get(end-1),Some(I::Jump{target}) if *target==head){return Err(Error::InvalidProgram);}
        match (snapshot,code.get(end)){
            (None,Some(I::ForeachRefEnd{cursor:c})) if *c==cursor=>{},
            (Some(s),Some(I::ForeachValueEnd{snapshot:t,cursor:c})) if s==*t&&*c==cursor=>{},
            _=>return Err(Error::InvalidProgram),
        }
        if owners[cursor].replace(pc).is_some(){return Err(Error::InvalidProgram);}
        if let Some(s)=snapshot{if owners[s].replace(pc).is_some(){return Err(Error::InvalidProgram);}}
        charge_units(remaining,end.checked_sub(head).and_then(|n|n.checked_add(1)).ok_or(Error::ResourceLimit)?)?;
        region[head..=end].fill(Some(pc));previous_end=Some(end);
    }
    if let Some(names)=names{
        charge_units(remaining,names.len())?;
        for (_,s) in names{if owners.get(*s).ok_or(Error::InvalidSlot)?.is_some(){return Err(Error::InvalidProgram);}}
    }
    for (pc,i) in code.iter().enumerate(){
        let owner=region[pc];
        let own_start=match i{
            I::LiveEdit{array,cursor,..}=>{
                let start=owner.ok_or(Error::InvalidProgram)?;
                if !matches!(code.get(start),Some(I::ForeachRefStart{array:a,cursor:c}) if a==array&&c==cursor){return Err(Error::InvalidProgram)}
                Some(start)
            },
            I::ForeachRefStart{..}|I::ForeachValueStart{..}=>{if owner.is_some(){return Err(Error::InvalidProgram);}Some(pc)},
            I::ForeachRefNext{..}|I::ForeachValueNext{..}=>{
                let start=owner.ok_or(Error::InvalidProgram)?;
                if pc!=start+1{return Err(Error::InvalidProgram);}Some(start)
            },
            I::ForeachRefEnd{..}|I::ForeachValueEnd{..}=>{
                let start=owner.ok_or(Error::InvalidProgram)?;
                if !matches!(code.get(start+1),Some(I::ForeachRefNext{end,..}|I::ForeachValueNext{end,..}) if *end==pc){return Err(Error::InvalidProgram);}
                Some(start)
            },_=>None,
        };
        let root=if let Some(start)=owner{
            match &code[start]{I::ForeachRefStart{array,..}|I::ForeachValueStart{array,..}=>Some(*array),_=>return Err(Error::InvalidProgram)}
        }else{None};
        let mut valid=true;let mut operands=0usize;let mut touches_root=false;
        crate::compiler::visit_instruction_slots(i,|s|{
            if let Some(n)=operands.checked_add(1){operands=n;}else{valid=false;}
            match owners.get(s){
                Some(Some(start))=>valid&=own_start==Some(*start),
                Some(None)=>{},None=>valid=false,
            }
            touches_root|=root==Some(s);
        });
        charge_units(remaining,operands.checked_add(1).ok_or(Error::ResourceLimit)?)?;
        if !valid{return Err(Error::InvalidProgram);}
        if let Some(root)=root{
            // Both families keep their active root stable. Scalar writes
            // through R (including an element of the snapshot) remain legal.
            // Only LiveEdit can publish structural edits or a COW snapshot.
            let allowed=match i{
                I::LiveEdit{..}=>true,
                I::VarDump{..}=>!touches_root,
                I::ForeachRefNext{..}|I::ForeachRefEnd{..}|I::ForeachValueNext{..}|I::ForeachValueEnd{..}=>true,
                I::ArrayGet{dst,array:_,key}|I::QuietArrayGet{dst,array:_,key}=>*dst!=root&&*key!=root,
                I::ArrayCount{dst,..}|I::TypeInspect{dst,..}=>*dst!=root,
                I::Return{..}=>true,
                I::Const{..}|I::Copy{..}|I::MoveTemporary{..}|I::BindAlias{..}|I::Binary{..}|I::IntDiv{..}|I::Unary{..}|I::Cast{..}|I::Truth{..}|I::Presence{..}|I::NullsafeCheck{..}|I::ErrorReporting{..}|I::StringLength{..}|I::StringRepeat{..}|I::Bin2Hex{..}|I::StringCompare{..}|I::InstanceOf{..}|I::GetClass{..}|I::Interpolate{..}|I::Clear{..}|I::Emit{..}|I::Jump{..}|I::JumpIfFalse{..}|I::UnhandledMatch|I::MatchFailure{..}=>!touches_root,
                _=>false,
            };
            if !allowed{return Err(Error::InvalidProgram);}
        }
        // End belongs to its region. Only its fallthrough leaves it; an
        // explicit return releases the complete frame, including snapshot.
        if let Some(target)=jump(i){
            if *region.get(target).ok_or(Error::InvalidTarget)?!=owner{return Err(Error::InvalidProgram);}
        }
    }
    Ok(region)
}

fn key_work(k:&ArrayKey)->Result<usize,Error>{
    let n=k.as_bytes().map_or(0,|b|b.len());
    if n>KEY_LIMIT{return Err(Error::ResourceLimit);}
    n.checked_mul(8).ok_or(Error::ResourceLimit)
}
fn start_work(a:&PhpArray)->Result<usize,Error>{
    let (links,cap)=a.registered_link_layout();let blocks=a.segment_count().unwrap_or(0);
    if a.len()>ENTRY_LIMIT||blocks>BLOCK_LIMIT||cap>LEDGER_LIMIT{return Err(Error::ResourceLimit);}
    if links>a.len()||links>cap{return Err(Error::InvalidProgram);}
    START_BASE.checked_add(a.len().checked_mul(32).ok_or(Error::ResourceLimit)?)
        .and_then(|n|n.checked_add(cap.checked_mul(8)?))
        .and_then(|n|n.checked_add(blocks.checked_mul(260)?)).ok_or(Error::ResourceLimit)
}
// One bounded preflight scan (not a heap scan) on RESET. Pay for the source
// geometry, actual ledger capacity, and every key before any COW or bind.
// The ordinary registered COW plan still charges separately if shared.
fn preflight(heap:&Heap,a:&PhpArray,remaining:&mut usize)->Result<(),Error>{
    charge_units(remaining,start_work(a)?)?;
    let mut seen=0usize;
    for pos in 0..a.len(){
        let (k,v)=a.entry(pos).ok_or(Error::InvalidProgram)?;
        charge_units(remaining,key_work(&k)?)?;
        if existing_reference(a,&k)?.is_some(){
            if !scalar(heap.dereference(v)?){return Err(Error::InvalidProgram);}
            seen=seen.checked_add(1).ok_or(Error::ResourceLimit)?;
        }else if !scalar(v){return Err(Error::InvalidProgram);}
    }
    if seen!=a.registered_link_layout().0{return Err(Error::InvalidProgram);}
    Ok(())
}
pub(in crate::execution) fn start(heap:&Heap,a:&mut PhpArray,remaining:&mut usize)->Result<(),Error>{
    preflight(heap,a,remaining)?;
    if let Some(next)=prepare(heap,a,remaining,true)?{*a=next;}
    Ok(())
}
// FE_RESET_R retains one actual logical table owner, with the same ledger and
// tokens. Never materialize COW at reset or clone individual reference cells.
pub(in crate::execution) fn snapshot(heap:&Heap,a:&PhpArray,remaining:&mut usize)->Result<PhpArray,Error>{
    preflight(heap,a,remaining)?;
    Ok(a.share())
}
// Snapshot entries are stable in the admitted region, but their scalar cells
// may change through other register aliases. Dereference at FETCH, not RESET.
// Fixed work includes cursor, scalar share, destination writes and metadata;
// key_work covers the bounded key/lookup and possible key materialization.
// Scalar bytes share their Rc; this is logical work, not a physical byte bound.
pub(in crate::execution) fn fetch_value(heap:&Heap,a:&PhpArray,index:usize,with_key:bool,string_limit:usize,remaining:&mut usize)->Result<Option<(Value,Option<Value>)>,Error>{
    charge_units(remaining,FETCH_BASE)?;
    if index>a.len(){return Err(Error::InvalidProgram);}
    if index==a.len(){return Ok(None);}
    let (k,raw)=a.entry(index).ok_or(Error::InvalidProgram)?;
    charge_units(remaining,key_work(&k)?)?;
    let _=existing_reference(a,&k)?;
    let value=heap.dereference(raw)?;
    if !scalar(value){return Err(Error::InvalidProgram);}
    let key=if with_key{Some(if let Some(n)=k.as_int(){Value::Int(n)}else{
        Value::Bytes(ByteString::from_bytes(k.as_bytes().ok_or(Error::InvalidProgram)?,string_limit)?)
    })}else{None};
    Ok(Some((value.share(),key)))
}
// Logical allowance for a possible new ledger reservation/rehash. Capacity is
// the real currently reported capacity, not len. A full ledger may rehash
// bounded keys; reserve/collision/allocator behavior is not a universal CPU
// or byte bound. The existing binding and block charges are NOT discounted.
fn growth_work(links:usize,cap:usize)->Result<usize,Error>{
    if links>cap{return Err(Error::InvalidProgram);}
    if cap>LEDGER_LIMIT{return Err(Error::ResourceLimit);}
    GROWTH_BASE.checked_add(if links==cap{cap.checked_mul(8+8*KEY_LIMIT).ok_or(Error::ResourceLimit)?}else{0}).ok_or(Error::ResourceLimit)
}
// The verifier prevents any creation of another root table owner during the
// active region. Start detached it if shared; the blocks may still be shared.
// Ordered entry() is indexed, never a scan from the beginning. The binding
// primitive performs checked token acquisition and charges possible block copy.
pub(in crate::execution) fn fetch_key(a:&PhpArray,index:usize,with_key:bool,string_limit:usize,remaining:&mut usize)->Result<Option<(ArrayKey,Option<Value>)>,Error>{
    charge_units(remaining,FETCH_BASE)?;
    if !a.unique_table()||index>a.len(){return Err(Error::InvalidProgram);}
    if a.registered_link_layout().1>LEDGER_LIMIT{return Err(Error::ResourceLimit);}
    if index==a.len(){return Ok(None);}
    let (k,_)=a.entry(index).ok_or(Error::InvalidProgram)?;
    charge_units(remaining,key_work(&k)?)?;
    if existing_reference(a,&k)?.is_none(){let (links,cap)=a.registered_link_layout();charge_units(remaining,growth_work(links,cap)?)?;}
    let key_value=if with_key{Some(if let Some(n)=k.as_int(){Value::Int(n)}else{
        Value::Bytes(ByteString::from_bytes(k.as_bytes().ok_or(Error::InvalidProgram)?,string_limit)?)
    })}else{None};
    Ok(Some((k,key_value)))
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::lifecycle::direct_links::BindingKind;
    fn table(segmented:bool)->PhpArray{let mut a=if segmented{PhpArray::new_segmented(ENTRY_LIMIT)}else{PhpArray::new(ENTRY_LIMIT)};a.append(Value::Int(7)).unwrap();a}
    fn heap()->Heap{Heap::new(128,8,1_048_576)}
    #[test]fn exact_start_budget_and_failed_cow_rollback(){
        for segmented in [false,true]{
            let h=heap();let mut a=table(segmented);let b=a.share();
            let init=START_BASE+32+if segmented{260}else{0};
            // No links: historical COW = 1 + 4*len + 0 capacity + 0 key bytes.
            let mut left=init+4;assert!(start(&h,&mut a,&mut left).is_err());assert!(a.shares_storage(&b));assert_eq!(left,3);
            let mut left=init+5;start(&h,&mut a,&mut left).unwrap();assert_eq!(left,0);assert!(!a.shares_storage(&b));
            assert!(matches!(a.value_at(0),Some(Value::Int(7))));assert!(matches!(b.value_at(0),Some(Value::Int(7))));
        }
    }
    #[test]fn fetch_and_bind_boundary(){
        for segmented in [false,true]{
            let mut h=heap();let mut a=table(segmented);let mut left=start_work(&a).unwrap();start(&h,&mut a,&mut left).unwrap();assert_eq!(left,0);
            let bind_work=if segmented{256}else{1};
            let mut left=FETCH_BASE+GROWTH_BASE+bind_work-1;
            let (k,_)=fetch_key(&a,0,false,64,&mut left).unwrap().unwrap();
            assert_eq!(super::super::bind(&mut h,&mut a,k,&mut left).unwrap_err(),Error::ResourceLimit);
            assert_eq!(left,bind_work-1);assert_eq!(a.registered_link_layout(),(0,0));assert!(matches!(a.value_at(0),Some(Value::Int(7))));
            let mut left=FETCH_BASE+GROWTH_BASE+bind_work;let (k,_)=fetch_key(&a,0,false,64,&mut left).unwrap().unwrap();
            let id=super::super::bind(&mut h,&mut a,k,&mut left).unwrap();assert_eq!(left,0);assert_eq!(h.tracked_table_element_links(id).unwrap(),1);
            assert_eq!(h.direct_reference_links(id).unwrap().total(),0);
            let mut left=FETCH_BASE;assert!(fetch_key(&a,1,false,64,&mut left).unwrap().is_none());assert_eq!(left,0);
        }
    }
    #[test]fn shared_active_and_singleton_at_reset(){
        for segmented in [false,true]{
            let mut h=heap();let mut a=table(segmented);let mut left=super::super::TOTAL_WORK;
            let id=super::super::bind(&mut h,&mut a,ArrayKey::int(0),&mut left).unwrap();
            h.transition_direct_link(BindingKind::Register,None,Some(id)).unwrap();
            let b=a.share();start(&h,&mut a,&mut left).unwrap();assert_eq!(h.tracked_table_element_links(id).unwrap(),2);assert_eq!(a.registered_element(&ArrayKey::int(0)),Some(id));
            drop(b);h.transition_direct_link(BindingKind::Register,Some(id),None).unwrap();
            let b=a.share();start(&h,&mut a,&mut left).unwrap();assert_eq!(h.tracked_table_element_links(id).unwrap(),1);assert_eq!(a.registered_link_layout(),(0,0));assert!(matches!(a.value_at(0),Some(Value::Int(7))));assert_eq!(b.registered_element(&ArrayKey::int(0)),Some(id));
        }
    }
    #[test]fn growth_uses_reported_capacity_and_preserves_failed_charge(){
        assert_eq!(growth_work(3,3).unwrap(),32+3*(8+8*256));assert_eq!(growth_work(2,3).unwrap(),32);
        let mut left=31;assert_eq!(charge_units(&mut left,GROWTH_BASE),Err(Error::ResourceLimit));assert_eq!(left,31);
        assert_eq!(growth_work(4,3),Err(Error::InvalidProgram));assert_eq!(growth_work(1,LEDGER_LIMIT+1),Err(Error::ResourceLimit));
    }
    #[test]fn binary_key_preflight_budget_and_value(){
        let h=heap();let mut a=PhpArray::new(8);let k=ArrayKey::bytes(b"x\0\xff");a.set(k.clone(),Value::Int(1)).unwrap();
        let base=start_work(&a).unwrap();let mut left=base+23;assert_eq!(start(&h,&mut a,&mut left),Err(Error::ResourceLimit));assert_eq!(left,23);assert_eq!(a.registered_link_layout(),(0,0));
        let mut left=base+24;start(&h,&mut a,&mut left).unwrap();assert_eq!(left,0);
        let mut left=FETCH_BASE+24+GROWTH_BASE;let (key,v)=fetch_key(&a,0,true,8,&mut left).unwrap().unwrap();assert_eq!(key,k);assert_eq!(left,0);let Some(Value::Bytes(s))=v else{panic!()};assert_eq!(s.as_bytes(),b"x\0\xff");
    }
    #[test]fn value_snapshot_exact_budget_and_owner_release(){
        for segmented in [false,true]{
            let h=heap();let a=table(segmented);let cost=START_BASE+32+if segmented{260}else{0};
            let mut left=cost-1;assert!(matches!(snapshot(&h,&a,&mut left),Err(Error::ResourceLimit)));assert_eq!(left,cost-1);assert!(a.unique_table());
            let mut left=cost;let s=snapshot(&h,&a,&mut left).unwrap();assert_eq!(left,0);assert!(a.shares_storage(&s));assert!(!a.unique_table());drop(s);assert!(a.unique_table());
        }
    }
    #[test]fn value_snapshot_no_token_duplication_live_fetch(){
        for segmented in [false,true]{
            let mut h=heap();let mut a=table(segmented);let mut left=super::super::TOTAL_WORK;
            let id=super::super::bind(&mut h,&mut a,ArrayKey::int(0),&mut left).unwrap();h.transition_direct_link(BindingKind::Register,None,Some(id)).unwrap();
            let mut left=start_work(&a).unwrap();let s=snapshot(&h,&a,&mut left).unwrap();assert_eq!(left,0);assert_eq!(h.tracked_table_element_links(id).unwrap(),1);assert_eq!(h.direct_reference_links(id).unwrap().total(),1);
            h.assign_reference(id,&Value::Int(19)).unwrap();let mut left=FETCH_BASE;let(v,k)=fetch_value(&h,&s,0,false,64,&mut left).unwrap().unwrap();assert!(matches!(v,Value::Int(19)));assert!(k.is_none());assert_eq!(left,0);
            h.transition_direct_link(BindingKind::Register,Some(id),None).unwrap();assert_eq!(h.tracked_table_element_links(id).unwrap(),1);drop(s);assert!(a.unique_table());
            let mut left=start_work(&a).unwrap();let s=snapshot(&h,&a,&mut left).unwrap();assert_eq!(h.tracked_table_element_links(id).unwrap(),1);drop(s);assert!(a.unique_table());
        }
    }
    #[test]fn value_fetch_binary_key_exact_charge(){
        let h=heap();let mut a=PhpArray::new(8);a.set(ArrayKey::bytes(b"x\0\xff"),Value::Int(1)).unwrap();
        let base=start_work(&a).unwrap();let mut left=base+23;assert!(matches!(snapshot(&h,&a,&mut left),Err(Error::ResourceLimit)));assert_eq!(left,23);assert!(a.unique_table());
        let mut left=base+24;let s=snapshot(&h,&a,&mut left).unwrap();assert_eq!(left,0);
        let mut left=FETCH_BASE+23;assert!(matches!(fetch_value(&h,&s,0,true,8,&mut left),Err(Error::ResourceLimit)));assert_eq!(left,23);
        let mut left=FETCH_BASE+24;let(v,k)=fetch_value(&h,&s,0,true,8,&mut left).unwrap().unwrap();assert!(matches!(v,Value::Int(1)));let Some(Value::Bytes(k))=k else{panic!()};assert_eq!(k.as_bytes(),b"x\0\xff");assert_eq!(left,0);
        let mut left=FETCH_BASE+24;assert!(fetch_value(&h,&s,0,true,2,&mut left).is_err());assert_eq!(left,0);assert!(a.shares_storage(&s));
    }
    #[test]fn value_snapshot_empty_and_exhausted(){
        let h=heap();let a=PhpArray::new(8);let mut left=START_BASE;let s=snapshot(&h,&a,&mut left).unwrap();assert_eq!(left,0);
        let mut left=FETCH_BASE;assert!(fetch_value(&h,&s,0,false,64,&mut left).unwrap().is_none());assert_eq!(left,0);
        let mut left=FETCH_BASE;assert!(matches!(fetch_value(&h,&s,1,false,64,&mut left),Err(Error::InvalidProgram)));assert_eq!(left,0);drop(s);assert!(a.unique_table());
    }
    #[test]fn value_snapshot_rejects_raw_reference(){
        let mut h=heap();let mut a=PhpArray::new(8);let id=h.reference_for(&Value::Int(1)).unwrap();a.set(ArrayKey::int(0),Value::Reference(id)).unwrap();
        let mut left=START_BASE+32;assert!(matches!(snapshot(&h,&a,&mut left),Err(Error::InvalidProgram)));assert_eq!(left,0);assert!(a.unique_table());assert_eq!(a.registered_link_layout(),(0,0));
    }
}

// Storage compacts on deletion. Only removing an already visited entry
// shifts the next unread index. Charge the search before any mutation.
pub(in crate::execution) fn before(a:&PhpArray,pos:usize,key:&ArrayKey,remaining:&mut usize)->Result<bool,Error>{
    if pos>a.len(){return Err(Error::InvalidProgram)}
    for i in 0..pos{
        let (k,_)=a.entry(i).ok_or(Error::InvalidProgram)?;
        charge_units(remaining,1+key_work(&k)?)?;
        if k==*key{return Ok(true)}
    }
    Ok(false)
}
