//! Conservative local ownership lowering. Only compiler-created array/byte
//! results, single static definition, all accesses within one basic block.
//! No inter-block liveness guesses, alias elimination or register reuse.
use super::{CompileError, I, Op, CastKind, Site, err};

#[derive(Clone, Copy, Default)]
struct Slot {
    pinned: bool,
    block: Option<usize>,
    definition: Option<usize>,
    last: usize,
    kind: u8, // 0 unknown, 1 array, 2 bytes
}
impl Slot {
    fn touch(&mut self, pc: usize, block: usize, def: Option<u8>) {
        if self.block.is_some_and(|b| b != block) { self.pinned = true; }
        self.block = Some(block);
        if let Some(kind) = def {
            if self.definition.is_some() || self.pinned { self.pinned = true; }
            self.definition = Some(pc);
            self.kind = kind;
        } else if self.definition.is_none() { self.pinned = true; }
        self.last = pc;
    }
}
fn target(i: &I) -> Option<usize> {
    match i { I::Jump{target} | I::JumpIfFalse{target,..} => Some(*target), I::ForeachNext{end,..}|I::ForeachRefNext{end,..}|I::ForeachValueNext{end,..} => Some(*end), _ => None }
}
fn terminator(i: &I) -> bool {
    matches!(i,I::Jump{..}|I::JumpIfFalse{..}|I::ForeachNext{..}|I::ForeachRefNext{..}|I::ForeachValueNext{..}|I::Terminate{..}|I::Return{..}|I::Throw{..}|I::StaticConstructorFault{..}|I::StaticCallArityFault|I::UnhandledMatch|I::MatchFailure{..})
}
fn kind(i: &I) -> u8 {
    match i { I::TypeInspect{op,..} if op.returns_bytes()=>2, I::ArrayNew{..}|I::IntegerRange{..}=>1, I::Binary{op:Op::Concat,..}|I::Cast{kind:CastKind::String,..}|I::Bin2Hex{..}|I::GetClass{..}|I::Interpolate{..}|I::StringRepeat{..}=>2, _=>0 }
}
fn filled<T: Clone>(n: usize, value: T, pos: usize) -> Result<Vec<T>,CompileError> {
    let mut v=Vec::new(); v.try_reserve_exact(n).map_err(|_|err(pos,"temporary analysis reservation"))?; v.resize(n,value); Ok(v)
}

#[derive(Clone, Copy)]
enum Access { Read, Define(u8), Pin }
fn accesses(i: &I, mut visit: impl FnMut(usize, Access)) {
    // Exhaustive operand inventory shared by the local and global passes.
    macro_rules! r { ($s:expr)=>{visit(*$s,Access::Read)} }
    macro_rules! w { ($s:expr,$k:expr)=>{visit(*$s,Access::Define($k))} }
    macro_rules! pin { ($s:expr)=>{visit(*$s,Access::Pin)} }
    macro_rules! keys { ($ss:expr)=>{for s in $ss {r!(s);}} }
    macro_rules! opt { ($s:expr)=>{if let Some(s)=$s {r!(s);}} }
    match i {
        I::BindGlobal{dst,..}=>pin!(dst),
        I::BindAlias{dst,src}=>{pin!(dst);pin!(src);},
        I::ElementPathBind{array,parent,key,src}=>{pin!(array);pin!(src);r!(parent);r!(key);},
        I::ElementPathAlias{dst,array,parent,key}=>{pin!(dst);pin!(array);r!(parent);r!(key);},
        I::ElementPathGet{dst,array,parent,key,..}=>{r!(array);r!(parent);r!(key);w!(dst,0);},
        I::ElementBind{array,key,src}=>{pin!(array);pin!(src);r!(key);},
        I::ElementAlias{dst,array,key}=>{pin!(dst);pin!(array);r!(key);},
        I::PropertyAlias{dst,object,..}=>{pin!(dst);r!(object);},
        I::PropertyBind{object,src,..}=>{r!(object);pin!(src);},
        I::PropertyUnset{object,..}=>r!(object),
        I::ObjectNew{dst}|I::ClassNew{dst,..}|I::Const{dst,..}=>w!(dst,0),
        I::DeclareGlobalConstant{src,..}=>r!(src),
        I::ReadGlobalConstant{dst,..}=>w!(dst,0),
        I::DefineGlobalConstant{dst,name,value,case_insensitive}=>{r!(name);r!(value);opt!(case_insensitive);w!(dst,0);},
        I::LookupGlobalConstant{dst,name,..}=>{r!(name);w!(dst,0);},
        I::BindClosure{dst,closure,object,scope,..}=>{r!(closure);r!(object);opt!(scope);w!(dst,0);},
        I::MissingMethod{receiver,..}=>r!(receiver),
        I::ErrorExceptionNew{dst,args}=>{for slot in args {opt!(slot);} w!(dst,0);},
        I::ThrowableNew{dst,args,..}=>{for slot in args {opt!(slot);} w!(dst,0);},
        I::Throw{src}=>r!(src),
        I::ArrayNew{dst}=>w!(dst,1),
        I::IntegerRange{dst,start,end,step}=>{r!(start);r!(end);opt!(step);w!(dst,1);},
        I::ComputedRead{dst,object,key,..}=>{r!(object);r!(key);w!(dst,0);},
        I::PropertyGet{dst,object,..}|I::QuietPropertyGet{dst,object,..}=>{r!(object);w!(dst,0);},
        I::PropertySet{object,src,..}=>{r!(object);r!(src);},
        I::Sequence{dst,args,..}|I::Call{dst,args,..}|I::MethodCall{dst,args,..}|I::CloneCall{dst,args}|I::DebugCall{dst,args}|I::MethodNamedCall{dst,args,..}=>{for s in args {pin!(s);} w!(dst,0);},
        I::ExceptionHandler{dst,src}=>{opt!(src);w!(dst,0);},
        I::ShutdownRegister{args}=>keys!(args),
        I::TrackDestructor{src}=>r!(src),
        I::RequestEnd{base}=>pin!(base),
        I::Drain{dst,args,..}=>{for s in args{pin!(s);}pin!(dst);},
        I::RequestCall{dst,callable,args}=>{pin!(callable);for s in args{pin!(s);}pin!(dst);},
        I::HandlerSet{dst,src,level,..}=>{r!(src);r!(level);w!(dst,0);},
        I::HandlerRestore{dst}=>w!(dst,0),
        I::DiagnosticPrepare{base,src,level,..}=>{
            r!(src);opt!(level);
            for i in *base..=*base+7 {visit(i,Access::Pin);}
        },
        I::DiagnosticFinish{base}=>{for i in *base..=*base+7 {visit(i,Access::Pin);}},
        I::HandlerCall{dst,callable,args}|I::DynamicCall { dst, callable, args } => { pin!(callable); for s in args { pin!(s); } w!(dst,0); },
        I::DynamicArrayCall { dst, callable, arguments } => { pin!(callable); pin!(arguments); w!(dst,0); },
        // Ref captures replace the source with a registered heap cell; it
        // remains a live variable and may not be reclaimed as a temporary.
        I::CreateClosure { dst, captures, .. } => { for (source, _, _) in captures { pin!(source); } w!(dst,0); },
        I::CloneObject{dst,src,..}|I::Copy{dst,src}|I::MethodReceiver{dst,src,..}|I::MethodNamedReceiver{dst,src,..}|I::MoveTemporary{dst,src}|I::Unary{dst,src,..}|I::Truth{dst,src,..}|I::Presence{dst,src,..}|I::NullsafeCheck{dst,src}=>{r!(src);w!(dst,0);},
        I::Cast{dst,src,..}=>{r!(src);w!(dst,kind(i));},
        I::Relation{dst,src,rhs,..}=>{r!(src);r!(rhs);w!(dst,0);},
        I::GcControl{dst,..}|I::CalledClass{dst}|I::LexicalClass{dst,..}=>w!(dst,0),
        I::PrintTrace{dst,options,limit,..}=>{opt!(options);opt!(limit);w!(dst,0);},
        I::FrameArgs{dst,index,..}=>{opt!(index);w!(dst,0);},
        I::ParentClass{dst,src,..}=>{opt!(src);w!(dst,0);},
        I::AliasConflict{..}|I::Deprecation{..}=>{},
        I::ErrorReporting{dst,src}|I::StringLength{dst,src}=>{r!(src);w!(dst,0);},
        I::TypeInspect{dst,src,..}=>{r!(src);w!(dst,kind(i));},
        I::StringRepeat{dst,src,times}=>{r!(src);r!(times);w!(dst,2);},
        I::Bin2Hex{dst,src}|I::GetClass{dst,src}=>{r!(src);w!(dst,2);},
        I::InstanceOf{dst,src,..}=>{r!(src);w!(dst,0);},
        I::StringCompare{dst,left,right,length,..}=>{r!(left);r!(right);opt!(length);w!(dst,0);},
        I::Interpolate{dst,parts}=>{keys!(parts);w!(dst,2);},
        I::Binary{dst,left,right,..}|I::IntDiv{dst,left,right}=>{r!(left);r!(right);w!(dst,kind(i));},
        I::Leave{cleanup,..}=>keys!(cleanup),
        I::FinallyRegion{protected_cleanup,handler_cleanup,..}=>{
            keys!(protected_cleanup);keys!(handler_cleanup);
        },
        I::FinallyEnd{..}=>{},
        I::TryRegion{catches,cleanup,..}=>{
            for clause in catches {opt!(&clause.binding);}
            keys!(cleanup);
        },
        I::Silence{..}|I::Jump{..}|I::UnhandledMatch|I::StaticConstructorFault{..}|I::StaticCallArityFault|I::StaticMethodAccess{..}=>{},
        I::ResolveStaticMethodName{target,name,..}=>{pin!(name);w!(target,0);},
        I::MatchFailure{subject}=>r!(subject),
        I::Terminate{src}|I::JumpIfFalse{src,..}|I::Return{src}|I::Emit{src}=>r!(src),
        I::VerifyParameter { slot, .. } | I::VerifyGeneralParameter { slot, .. } => { r!(slot); w!(slot,0); },
        I::VerifyReturn { src, dst } => { opt!(src); w!(dst,0); },
        I::VarDump { args } => keys!(args),
        I::PrintR { dst, src, return_flag } => { r!(src); opt!(return_flag); w!(dst,0); },
        I::ArrayGet{dst,array,key}|I::QuietArrayGet{dst,array,key}|I::DestructureGet{dst,array,key}=>{r!(array);r!(key);w!(dst,0);},
        I::DimensionAssign{root,parents,key,src,result,..}=>{r!(root);keys!(parents);r!(key);r!(src);if let Some(s)=result{w!(s,0);}},
        I::ArraySet{array,key,src}=>{r!(array);opt!(key);r!(src);},
        I::ArrayPathSet{array,parents,key,src}=>{r!(array);keys!(parents);opt!(key);r!(src);},
        I::ArrayPathUnset{array,keys}=>{r!(array);keys!(keys);},
        I::PropertyArraySet{object,parents,key,src,..}=>{r!(object);keys!(parents);opt!(key);r!(src);},
        I::PropertyArrayUnset{object,keys,..}=>{r!(object);keys!(keys);},
        I::ObjectVars{dst,src}=>{r!(src);w!(dst,0);},
        I::PropertyUpdateGuard{object,value,..}=>{r!(object);r!(value);},
        I::SpreadCheck{array,key}=>{r!(array);r!(key);},
        I::VerifyUnpackArray { src, .. } => r!(src),
        I::ArrayCount{dst,array}=>{r!(array);w!(dst,0);},
        I::Clear{slot}=>pin!(slot),
        I::LiveEdit{array,cursor,edit}=>{
            use crate::execution::LiveEdit;
            pin!(array);pin!(cursor);
            match edit{LiveEdit::Set(k,v)=>{opt!(k);r!(v);},LiveEdit::Remove(k)=>r!(k),LiveEdit::Snapshot(dst)=>pin!(dst)}
        },
        I::ArrayUnset{array,key}=>{r!(array);r!(key);},
        I::ForeachNext{snapshot,cursor,key,value,..}=>{pin!(snapshot);pin!(cursor);pin!(value);if let Some(s)=key{pin!(s);}},
        I::ForeachRefStart{array,cursor}=>{pin!(array);pin!(cursor);},
        I::ForeachRefNext{array,cursor,key,value,..}=>{pin!(array);pin!(cursor);pin!(value);if let Some(s)=key{pin!(s);}},
        I::ForeachRefEnd{cursor}=>pin!(cursor),
        I::ForeachValueStart{array,snapshot,cursor}=>{pin!(array);pin!(snapshot);pin!(cursor);},
        I::ForeachValueNext{snapshot,cursor,key,value,..}=>{pin!(snapshot);pin!(cursor);pin!(value);if let Some(s)=key{pin!(s);}},
        I::ForeachValueEnd{snapshot,cursor}=>{pin!(snapshot);pin!(cursor);},
    }
}

pub(super) fn visit_slots(i:&I,mut visit:impl FnMut(usize)){accesses(i,|s,_|visit(s));}

/// Check the finished body of a receiver-bound closure, including instructions
/// rewritten by the compiler. A by-value read may share the object identity;
/// no register write, alias promotion, consuming move, or cleanup may target it.
pub(super) fn immutable_receiver(code: &[I], receiver: usize) -> bool {
    code.iter().all(|i| match i {
        I::CreateClosure { dst, captures, .. } => *dst != receiver
            && captures.iter().all(|&(from, _, by_ref)| from != receiver || !by_ref),
        I::TryRegion { catches, cleanup, .. } => !cleanup.contains(&receiver)
            && catches.iter().all(|clause| clause.binding != Some(receiver)),
        I::FinallyRegion { protected_cleanup, handler_cleanup, .. } =>
            !protected_cleanup.contains(&receiver) && !handler_cleanup.contains(&receiver),
        I::Leave { cleanup, .. } => !cleanup.contains(&receiver),
        I::MoveTemporary { dst, src } => *dst != receiver && *src != receiver,
        I::DimensionAssign { root, property, result, .. } =>
            (*root != receiver || property.is_some()) && *result != Some(receiver),
        I::ArraySet { array, .. } | I::ArrayPathSet { array, .. }
        | I::ArrayPathUnset { array, .. } | I::ArrayUnset { array, .. } => *array != receiver,
        _ => {
            let mut valid = true;
            accesses(i, |slot, access| {
                if slot == receiver && !matches!(access, Access::Read) { valid = false; }
            });
            valid
        },
    })
}

mod global;

pub(super) fn lower_all(code: &mut Vec<I>, count: usize, variables: &[(&[u8],usize)], remaining: usize, pos: usize, sites: &mut [Site]) -> Result<usize,CompileError> {
    // Existing rewrites build only ordinary CFG edges and relocate ordinary
    // branch targets. Keep the compiler's original lifetimes for this body.
    if code.iter().any(|i| matches!(i, I::TryRegion { .. } | I::FinallyRegion { .. } | I::Throw { .. } | I::StaticConstructorFault { .. } | I::ResolveStaticMethodName { .. })) { return Ok(0); }
    let local=lower(code,count,variables,remaining,pos,sites)?;
    let global=global::lower(code,count,variables,remaining-local,pos,sites)?;
    Ok(local+global)
}

/// Returns extra instructions, charged to the existing module-wide limit.
/// Moves preserve the original instruction/fuel count. If clears do not fit,
/// retain all old lifetimes except the proven ownership transfers.
pub(super) fn lower(code: &mut Vec<I>, count: usize, variables: &[(&[u8],usize)], remaining: usize, pos: usize, sites: &mut [Site]) -> Result<usize,CompileError> {
    if !code.iter().any(|i|kind(i)!=0) { return Ok(0); }
    let n=code.len();
    let mut leaders=filled(n,false,pos)?;
    for (pc,i) in code.iter().enumerate() {
        if let Some(t)=target(i) { *leaders.get_mut(t).ok_or_else(||err(pos,"temporary invalid target"))?=true; }
        if terminator(i) && pc+1<n { leaders[pc+1]=true; }
    }
    let mut slots=filled(count,Slot::default(),pos)?;
    for (_,s) in variables { slots[*s].pinned=true; }
    let mut block=0;
    for (pc,i) in code.iter().enumerate() {
        if leaders[pc] { block=pc; }
        accesses(i, |s,a| match a {
            Access::Read=>slots[s].touch(pc,block,None),
            Access::Define(k)=>slots[s].touch(pc,block,Some(k)),
            Access::Pin=>slots[s].pinned=true,
        });
    }
    let mut clears=Vec::new();
    clears.try_reserve_exact(count).map_err(|_|err(pos,"temporary cleanup reservation"))?;
    for (s,info) in slots.iter().enumerate() {
        if info.pinned || info.kind==0 || info.definition.is_none() {continue;}
        let pc=info.last;
        if let I::Copy{dst,src}=&code[pc] {
            let (dst,src)=(*dst,*src);
            if src==s && dst!=s {code[pc]=I::MoveTemporary{dst,src};continue;}
        }
        // Release array literals after their last local consumer. Bytes only
        // move on Copy for now: avoid extra dispatch in string/echo hot loops.
        if info.kind==1 && !terminator(&code[pc]) && !matches!(&code[pc],I::Call{..}|I::MoveTemporary{..}) {
            clears.push((pc,s));
        }
    }
    let extra=clears.len();
    if extra==0 || extra>remaining {return Ok(0);}
    let new_len=n.checked_add(extra).ok_or_else(||err(pos,"temporary instruction limit"))?;
    clears.sort_unstable();
    let mut map=filled(n,0usize,pos)?;
    let mut expanded=Vec::new();expanded.try_reserve_exact(new_len).map_err(|_|err(pos,"temporary code reservation"))?;
    let mut pending=clears.into_iter().peekable();
    for (pc,i) in std::mem::take(code).into_iter().enumerate() {
        map[pc]=expanded.len();expanded.push(i);
        while pending.peek().is_some_and(|(at,_)|*at==pc) {
            let (_,slot)=pending.next().ok_or_else(||err(pos,"temporary cleanup plan"))?;
            expanded.push(I::Clear{slot});
        }
    }
    for i in &mut expanded {
        match i {
            I::Jump{target}|I::JumpIfFalse{target,..}|I::ForeachNext{end:target,..}|I::ForeachRefNext{end:target,..}|I::ForeachValueNext{end:target,..}=>*target=map[*target],
            _=>{},
        }
    }
    for site in sites { site.pc = map[site.pc]; }
    *code=expanded;
    Ok(extra)
}

// The return-shape proof is complete before this source-only pass. A table
// returned by Call must not linger as a second anonymous semantic owner.
// Accept immediate consumption (after mandatory argument clears) only. Unlike
// optional literal cleanup, failure to prove or reserve this cleanup rejects
// the program. No change to the ordinary non-element domain.
pub(super) fn lower_return_calls(code:&mut Vec<I>,count:usize,variables:&[(&[u8],usize)],returns:&[bool],remaining:usize,pos:usize,sites:&mut [Site])->Result<usize,CompileError>{
    if !code.iter().any(|i|matches!(i,I::Call{function,..} if returns.get(*function)==Some(&true))){return Ok(0);}
    let mut origins=filled(count,None::<usize>,pos)?;
    let mut named=filled(count,false,pos)?;
    for (_,s) in variables{named[*s]=true;}
    for (pc,i) in code.iter().enumerate(){
        if let I::Call{dst,function,args}=i{
            if returns.get(*function)!=Some(&true){continue;}
            let end=pc.checked_add(args.len()).ok_or_else(||err(pos,"return cleanup overflow"))?;
            if end>=code.len(){return Err(err(pos,"return cleanup missing arguments"));}
            if named[*dst] || origins[*dst].replace(end).is_some(){return Err(err(pos,"return result is not a unique temporary"));}
        }
    }
    // A single definition and exactly one read or explicit clear. Any alias,
    // frame argument pin, repeated use, or cross-block use remains unsupported.
    let mut definitions=filled(count,0usize,pos)?;
    let mut uses=filled(count,0usize,pos)?;
    let mut consumer=filled(count,0usize,pos)?;
    let mut bad=filled(count,false,pos)?;
    for (pc,i) in code.iter().enumerate(){
        accesses(i,|s,a|{
            if origins[s].is_none(){return;}
            match a{
                Access::Define(_)=>definitions[s]+=1,
                Access::Read=>{uses[s]+=1;consumer[s]=pc;},
                Access::Pin=>{
                    if matches!(i,I::Clear{slot} if *slot==s){
                        // TypeInspect borrows the table and immediately retires
                        // its unique anonymous owner. The adjacent clear is
                        // part of that one consumption, not a second use.
                        if !pc.checked_sub(1).and_then(|prev|code.get(prev))
                            .is_some_and(|prev|matches!(prev,I::TypeInspect{src,..} if *src==s)) {
                            uses[s]+=1;consumer[s]=pc;
                        }
                    }else{bad[s]=true;}
                },
            }
        });
    }
    let mut clears=Vec::new();clears.try_reserve_exact(count).map_err(|_|err(pos,"return cleanup reservation"))?;
    for (s,origin) in origins.into_iter().enumerate(){
        let Some(end)=origin else{continue;};
        if bad[s]||definitions[s]!=1||uses[s]>1{return Err(err(pos,"unproved ownership of call result"));}
        if uses[s]==0{clears.push((end,s));continue;}
        let pc=consumer[s];
        if pc!=end+1{return Err(err(pos,"table call result needs immediate consumption"));}
        match &code[pc]{
            I::Copy{dst,src} if *src==s&&*dst!=s=>{let dst=*dst;code[pc]=I::MoveTemporary{dst,src:s};},
            I::Return{src} if *src==s=>{},
            I::Clear{slot} if *slot==s=>{},
            I::ArrayCount{dst,array} if *array==s&&*dst!=s=>clears.push((pc,s)),
            I::TypeInspect{dst,src,..} if *src==s&&*dst!=s
                && matches!(code.get(pc+1),Some(I::Clear{slot}) if *slot==s)=>{},
            _=>return Err(err(pos,"unsupported table call result consumer")),
        }
    }
    let extra=clears.len();
    if extra>remaining{return Err(err(pos,"table return cleanup instruction limit"));}
    if extra==0{return Ok(0);}
    let n=code.len();let new_len=n.checked_add(extra).ok_or_else(||err(pos,"return cleanup instruction limit"))?;
    clears.sort_unstable();let mut map=filled(n,0usize,pos)?;
    let mut expanded=Vec::new();expanded.try_reserve_exact(new_len).map_err(|_|err(pos,"return cleanup code reservation"))?;
    let mut pending=clears.into_iter().peekable();
    for (pc,i) in std::mem::take(code).into_iter().enumerate(){
        map[pc]=expanded.len();expanded.push(i);
        while pending.peek().is_some_and(|(at,_)|*at==pc){
            let (_,slot)=pending.next().ok_or_else(||err(pos,"return cleanup plan"))?;
            expanded.push(I::Clear{slot});
        }
    }
    for i in &mut expanded{
        match i{I::Jump{target}|I::JumpIfFalse{target,..}|I::ForeachNext{end:target,..}|I::ForeachRefNext{end:target,..}|I::ForeachValueNext{end:target,..}=>*target=*map.get(*target).ok_or_else(||err(pos,"return cleanup jump target"))?,_=>{}}
    }
    for site in sites { site.pc = map[site.pc]; }
    *code=expanded;Ok(extra)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Value;
    #[test]
    fn mandatory_return_cleanup_requires_budget() {
        let mut code=vec![I::Call{dst:0,function:0,args:vec![]},I::ArrayCount{dst:1,array:0},I::Return{src:1}];
        assert!(lower_return_calls(&mut code,2,&[],&[true],0,0,&mut []).is_err());
    }
    #[test]
    fn delayed_return_copy_is_not_proven() {
        let mut code=vec![I::Call{dst:0,function:0,args:vec![]},I::Const{dst:1,value:Value::Int(1)},I::Copy{dst:2,src:0},I::Return{src:1}];
        assert!(lower_return_calls(&mut code,3,&[(b"a",2)],&[true],8,0,&mut []).is_err());
    }
    #[test]
    fn branch_crossing_is_not_consumed() {
        let mut code=vec![I::ArrayNew{dst:0},I::Jump{target:2},I::Copy{dst:1,src:0},I::Return{src:1}];
        assert_eq!(lower(&mut code,2,&[],16,0,&mut []).unwrap(),0);
        assert!(matches!(&code[2],I::Copy{..}));
    }
    #[test]
    fn multiple_writes_are_not_consumed() {
        let mut code=vec![I::ArrayNew{dst:0},I::ArrayNew{dst:0},I::Copy{dst:1,src:0},I::Return{src:1}];
        assert_eq!(lower(&mut code,2,&[],16,0,&mut []).unwrap(),0);
        assert!(matches!(&code[2],I::Copy{..}));
    }
    #[test]
    fn alias_exposure_pins_source() {
        let mut code=vec![I::ArrayNew{dst:0},I::BindAlias{dst:1,src:0},I::Copy{dst:2,src:0},I::Return{src:2}];
        assert_eq!(lower(&mut code,3,&[],16,0,&mut []).unwrap(),0);
        assert!(matches!(&code[2],I::Copy{..}));
    }
    #[test]
    fn no_room_for_clear_keeps_old_lifetime() {
        let mut code=vec![I::ArrayNew{dst:0},I::ArrayCount{dst:1,array:0},I::Return{src:1}];
        assert_eq!(lower(&mut code,2,&[],0,0,&mut []).unwrap(),0);
        assert_eq!(code.len(),3);
    }
    #[test]
    fn relocation_preserves_branch_entry() {
        let mut code=vec![I::Const{dst:0,value:Value::Bool(false)},I::JumpIfFalse{src:0,target:5},I::ArrayNew{dst:1},I::ArrayCount{dst:2,array:1},I::Jump{target:6},I::Const{dst:2,value:Value::Int(9)},I::Return{src:2}];
        assert_eq!(lower(&mut code,3,&[],16,0,&mut []).unwrap(),1);
        assert!(matches!(&code[1],I::JumpIfFalse{target:6,..}));
        assert!(matches!(&code[4],I::Clear{slot:1}));
        assert!(matches!(&code[5],I::Jump{target:7}));
    }
    #[test]
    fn existing_clear_is_not_duplicated() {
        let mut code=vec![I::ArrayNew{dst:0},I::ArrayCount{dst:1,array:0},I::Clear{slot:0},I::Return{src:1}];
        assert_eq!(lower(&mut code,2,&[],16,0,&mut []).unwrap(),0);
        assert_eq!(code.len(),4);
    }
}
