//! First closed source domain for element aliases. The abstract interpreter is
//! a compile/IR validation pass, not a runtime graph scan or a second VM.
//! Tables contain only scalars or registered scalar cells. A disjoint class of
//! reference cells owns flat tables; it is never eligible as an element.
//! Calls and successful return shapes are monomorphic (scalar or flat table).
//! In source programs array copies use semantic owners; an anonymous Call
//! result has a mandatory compiler ownership-lowering obligation.
use super::{Instruction as I, Error, scalar, Function};
use crate::{ArrayKey, Heap, PhpArray, ReferenceId, Value};
use crate::data::PackedValues;
use crate::lifecycle::{RegisteredCowError, TableLinkError};

pub(super) mod nested;
pub(super) mod foreach_ref;

pub(super) const TOTAL_WORK: usize = 64 * 1024 * 1024;
// Bit-set lattice: all possible raw register kinds, including undefined.
// R owns only a scalar; T owns only a flat table. No write changes a cell
// between these classes, even through another register or a called function.
const U:u8=1; const S:u8=2; const A:u8=4; const R:u8=8; const T:u8=16;
// E is a fresh empty table (only in the new domain). N is a nonempty
// ordinary parent of flat children. Neither E nor N can be a cell payload
// of an element. N is never a reference-root payload.
const E:u8=32; const N:u8=64;
pub(crate) fn has_nested_paths(code:&[I],functions:&[Function])->bool{
    std::iter::once(code).chain(functions.iter().map(|f|f.code.as_slice()))
        .any(|body|body.iter().any(|i|matches!(i,I::ElementPathAlias{..}|I::ElementPathBind{..}|I::ElementPathGet{..})))
}
fn table_return(k:u8)->bool{k==A||k==N}
fn nested_slot(states:&[u8],s:usize)->Result<(),Error>{if at(states,s)?==N{Ok(())}else{Err(Error::InvalidProgram)}}
fn flat_written(states:&mut [u8],s:usize)->Result<(),Error>{
    let k=at(states,s)?;if k&E!=0{bind_state(states,s,(k&!E)|A)?;}Ok(())
}
const MAX_STATE_BYTES:usize=8*1024*1024;
pub(crate) const MAX_ANALYSIS_WORK:usize=64*1024*1024;
fn at(states:&[u8],s:usize)->Result<u8,Error>{states.get(s).copied().ok_or(Error::InvalidSlot)}
fn scalar_slot(states:&[u8],s:usize)->Result<(),Error>{
    let k=at(states,s)?;if k!=0 && k & !(S|R)==0{Ok(())}else{Err(Error::InvalidProgram)}
}
fn array_kind(k:u8)->bool{k!=0 && k & !(A|T|E)==0}
fn array_slot(states:&[u8],s:usize)->Result<(),Error>{
    if array_kind(at(states,s)?){Ok(())}else{Err(Error::InvalidProgram)}
}
fn store(states:&mut [u8],dst:usize,kind:u8)->Result<(),Error>{
    let dest=states.get_mut(dst).ok_or(Error::InvalidSlot)?;
    let refs=*dest & (R|T);
    if refs!=0 {
        if !matches!((refs,kind),(R,S)|(T,A)|(T,E)){return Err(Error::InvalidProgram);}
        *dest=refs|if *dest & !(R|T) != 0 {if kind==E{A}else{kind}}else{0};
    }else{*dest=kind;}
    Ok(())
}
fn bind_state(states:&mut [u8],s:usize,kind:u8)->Result<(),Error>{
    *states.get_mut(s).ok_or(Error::InvalidSlot)?=kind;Ok(())
}
fn filled<T:Clone>(count:usize,value:T)->Result<Vec<T>,Error>{
    let mut v=Vec::new();v.try_reserve_exact(count).map_err(|_|Error::ResourceLimit)?;v.resize(count,value);Ok(v)
}
// Unknown call results stop propagation along that edge during inference.
// No guessed type is used to admit a successor. The final pass has no blocked
// edges. All calls still establish exactly one parameter shape.
fn transfer(i:&I,states:&mut [u8],is_named:&impl Fn(usize)->bool,source_names:bool,is_argument:&impl Fn(usize)->bool,is_call_result:&impl Fn(usize)->bool,functions:&[Function],shapes:&mut [[u8;super::MAX_ARGS]],returns:&[u8],allow_array_return:bool,nested:bool,next:Option<&I>,in_foreach:bool,summary:&mut Summary)->Result<bool,Error>{
        match i {
            I::Const{dst,value} if scalar(value)=>store(states,*dst,S)?,
            I::ArrayNew{dst}=>store(states,*dst,if nested{E}else{A})?,
            I::IntegerRange{dst,start,end,step}=>{
                scalar_slot(states,*start)?;
                scalar_slot(states,*end)?;
                if let Some(step)=step{scalar_slot(states,*step)?;}
                store(states,*dst,if nested{E}else{A})?;
            },
            I::Copy{dst,src}=>{
                let k=at(states,*src)?;
                if in_foreach{scalar_slot(states,*src)?;}
                if array_kind(k)||k==N {
                    if (!is_named(*dst)&&!is_argument(*dst))||(!is_named(*src)&&!is_call_result(*src)){return Err(Error::InvalidProgram);}
                    store(states,*dst,if k==N{N}else{A})?;
                }else{scalar_slot(states,*src)?;store(states,*dst,S)?;}
            },
            I::MoveTemporary{dst,src}=>{
                let k=at(states,*src)?;
                if (in_foreach&&k!=S)||dst==src||!matches!(k,A|S|E|N)||(source_names&&is_named(*src)){
                    return Err(Error::InvalidProgram);
                }
                // Array moves into anonymous registers could later masquerade as
                // additional owners at source level; only transfer to a name.
                if matches!(k,A|E|N)&&!is_named(*dst)&&!is_argument(*dst){return Err(Error::InvalidProgram);}
                store(states,*dst,if k==E{A}else{k})?;bind_state(states,*src,U)?;
            },
            I::BindAlias{dst,src}=>{
                if (!is_named(*dst)&&!is_argument(*dst))||!is_named(*src){return Err(Error::InvalidProgram);}
                let k=at(states,*src)?;
                if in_foreach&&k & !(U|S|R)!=0{return Err(Error::InvalidProgram);}
                let cell=if array_kind(k){T}else if k!=0 && k & !(U|S|R)==0{R}else{return Err(Error::InvalidProgram);};
                bind_state(states,*src,cell)?;bind_state(states,*dst,cell)?;
            },
            I::ForeachRefStart{array,cursor}=>{
                let k=at(states,*array)?;
                if k==0||k & !(A|E)!=0||at(states,*cursor)?!=U{return Err(Error::InvalidProgram);}
                bind_state(states,*cursor,S)?;
            },
            I::ForeachRefNext{array,cursor,key,value,..}=>{
                let k=at(states,*array)?;
                if k==0||k & !(A|E)!=0||at(states,*cursor)?!=S||!is_named(*value)||at(states,*value)? & !(U|S|R)!=0{return Err(Error::InvalidProgram);}
                if let Some(dst)=key{if !is_named(*dst)||at(states,*dst)? & !(U|S|R)!=0{return Err(Error::InvalidProgram);}}
                flat_written(states,*array)?;bind_state(states,*value,R)?;
                if let Some(dst)=key{store(states,*dst,S)?;}
                // Only the successful edge receives these writes. Exhaustion
                // keeps the incoming value/key states (including Undefined).
            },
            I::ForeachRefEnd{cursor}=>{if at(states,*cursor)?!=S{return Err(Error::InvalidProgram);}bind_state(states,*cursor,U)?;},
            I::ForeachValueStart{array,snapshot,cursor}=>{
                let k=at(states,*array)?;
                if !is_named(*array)||k==0||k&!(A|E)!=0||at(states,*snapshot)?!=U||at(states,*cursor)?!=U{return Err(Error::InvalidProgram);}
                bind_state(states,*snapshot,A)?;bind_state(states,*cursor,S)?;
            },
            I::ForeachValueNext{snapshot,cursor,key,value,..}=>{
                if at(states,*snapshot)?!=A||at(states,*cursor)?!=S||!is_named(*value)||at(states,*value)?&!(U|S|R)!=0{return Err(Error::InvalidProgram);}
                if let Some(dst)=key{if !is_named(*dst)||at(states,*dst)?&!(U|S|R)!=0{return Err(Error::InvalidProgram);}}
                // Assignment, not binding. On the success edge a retained R
                // stays R; undefined/plain paths become scalar. Empty edge
                // retains its input, including Undefined, as for ref fetch.
                store(states,*value,S)?;
                if let Some(dst)=key{store(states,*dst,S)?;}
            },
            I::ForeachValueEnd{snapshot,cursor}=>{
                if at(states,*snapshot)?!=A||at(states,*cursor)?!=S{return Err(Error::InvalidProgram);}
                bind_state(states,*snapshot,U)?;bind_state(states,*cursor,U)?;
            },
            I::ElementAlias{dst,array,key}=>{
                if dst==array||(!is_named(*dst)&&!is_argument(*dst))||!is_named(*array){return Err(Error::InvalidProgram);}
                array_slot(states,*array)?;scalar_slot(states,*key)?;flat_written(states,*array)?;
                bind_state(states,*dst,R)?;
            },
            I::ElementBind{array,key,src}=>{
                if array==src||!is_named(*array)||(!is_named(*src)&&!(is_argument(*src)&&at(states,*src)?==R))||at(states,*src)? & !(U|S|R) != 0{return Err(Error::InvalidProgram);}
                array_slot(states,*array)?;scalar_slot(states,*key)?;flat_written(states,*array)?;bind_state(states,*src,R)?;
            },
            I::ElementPathAlias{dst,array,parent,key}=>{
                if dst==array||dst==parent||dst==key||array==parent||array==key||(!is_named(*dst)&&!is_argument(*dst))||!is_named(*array){return Err(Error::InvalidProgram);}
                nested_slot(states,*array)?;scalar_slot(states,*parent)?;scalar_slot(states,*key)?;bind_state(states,*dst,R)?;
            },
            I::ElementPathBind{array,parent,key,src}=>{
                if array==src||array==parent||array==key||!is_named(*array)||(!is_named(*src)&&!(is_argument(*src)&&at(states,*src)?==R))||at(states,*src)? & !(U|S|R)!=0{return Err(Error::InvalidProgram);}
                nested_slot(states,*array)?;scalar_slot(states,*parent)?;scalar_slot(states,*key)?;bind_state(states,*src,R)?;
            },
            I::ElementPathGet{dst,array,parent,key,..}=>{
                if dst==array||dst==parent||dst==key||array==parent||array==key||!is_named(*array){return Err(Error::InvalidProgram);}
                nested_slot(states,*array)?;scalar_slot(states,*parent)?;scalar_slot(states,*key)?;store(states,*dst,S)?;
            },
            I::Sequence{dst,op,args} if op.searches_values()=>{
                if in_foreach || !op.accepts(args.len()){return Err(Error::InvalidProgram);}
                scalar_slot(states,args[0])?;
                array_slot(states,args[1])?;
                if let Some(strict)=args.get(2){scalar_slot(states,*strict)?;}
                store(states,*dst,S)?;
            },
            I::Call{dst,function,args}=>{
                let f=functions.get(*function).ok_or(Error::InvalidFunction)?;
                if args.len()!=f.params || args.len()>super::MAX_ARGS{return Err(Error::InvalidProgram);}
                for (index,arg) in args.iter().enumerate(){
                    let kind=at(states,*arg)?;let kind=if kind==E{A}else{kind};
                    if f.ref_mask & (1u32<<index)!=0 {
                        if kind!=R&&kind!=T{return Err(Error::InvalidProgram);}
                    }else if kind!=S&&kind!=A&&kind!=N{return Err(Error::InvalidProgram);}
                    let expected=&mut shapes.get_mut(*function).ok_or(Error::InvalidFunction)?[index];
                    if *expected!=0&&*expected!=kind{return Err(Error::InvalidProgram);}
                    *expected=kind;
                }
                // The VM transfers the argument owners; verified Clear instructions
                // after the call are now redundant but retain their fuel cost.
                for arg in args{bind_state(states,*arg,U)?;}
                let kind=*returns.get(*function).ok_or(Error::InvalidFunction)?;
                if kind==0{summary.blocked=true;return Ok(false);}
                store(states,*dst,kind)?;
            },
            I::Jump{..}|I::UnhandledMatch=>{},
            I::MatchFailure{subject}=>{at(states,*subject)?;},
            I::JumpIfFalse{src,..}=>scalar_slot(states,*src)?,
            I::ArraySet{array,key,src}=>{
                if let Some(k)=key{scalar_slot(states,*k)?;}
                let kind=at(states,*src)?;
                if nested&&kind!=0&&kind&!(A|E)==0 {
                    // Only a fresh builder or already-proved ordinary parent.
                    // Source-level parent construction uses compiler temporaries;
                    // each child temporary must die immediately after insertion.
                    if array==src||!matches!(at(states,*array)?,E|N)
                        ||(source_names&&(is_named(*array)||is_argument(*array)))
                        ||(!is_named(*src)&&!matches!(next,Some(I::Clear{slot}) if slot==src)){
                        return Err(Error::InvalidProgram);
                    }
                    bind_state(states,*array,N)?;
                }else{array_slot(states,*array)?;scalar_slot(states,*src)?;flat_written(states,*array)?;}
            },
            I::DimensionAssign{root,property:None,parents,key,src,result}=>{
                if parents.is_empty(){array_slot(states,*root)?;flat_written(states,*root)?;}
                else if nested&&parents.len()==1&&is_named(*root){nested_slot(states,*root)?;scalar_slot(states,parents[0])?;}
                else{return Err(Error::InvalidProgram);}
                scalar_slot(states,*key)?;scalar_slot(states,*src)?;
                if let Some(dst)=result {store(states,*dst,S)?;}
            },
            I::ArrayPathSet{array,parents,key,src} if nested&&parents.len()==1=>{
                if !is_named(*array){return Err(Error::InvalidProgram);}
                nested_slot(states,*array)?;scalar_slot(states,parents[0])?;scalar_slot(states,*src)?;
                if let Some(k)=key{scalar_slot(states,*k)?;}
            },
            I::ArrayPathUnset{array,keys} if nested&&keys.len()==2=>{
                if !is_named(*array){return Err(Error::InvalidProgram);}
                nested_slot(states,*array)?;scalar_slot(states,keys[0])?;scalar_slot(states,keys[1])?;
            },
            I::ArrayGet{dst,array,key}|I::QuietArrayGet{dst,array,key}=>{
                array_slot(states,*array)?;scalar_slot(states,*key)?;store(states,*dst,S)?;
            },
            I::ArrayUnset{array,key}=>{array_slot(states,*array)?;scalar_slot(states,*key)?;},
            I::ArrayCount{dst,array}=>{if at(states,*array)?!=N{array_slot(states,*array)?;}store(states,*dst,S)?;},
            I::Binary{dst,left,right,..}|I::IntDiv{dst,left,right}=>{scalar_slot(states,*left)?;scalar_slot(states,*right)?;store(states,*dst,S)?;},
            I::Cast{kind:super::CastKind::Array|super::CastKind::Object,..}=>return Err(Error::InvalidProgram),
            I::Unary{dst,src,..}|I::Cast{dst,src,..}|I::Truth{dst,src,..}|I::ErrorReporting{dst,src}|I::StringLength{dst,src}|I::Bin2Hex{dst,src}=>{scalar_slot(states,*src)?;store(states,*dst,S)?;},
            I::VarDump{args}=>{
                for &arg in args{
                    let k=at(states,arg)?;
                    if k==0 || k & !(S|A|E|N)!=0{return Err(Error::InvalidProgram);}
                }
            },
            I::LiveEdit{array,cursor,edit}=>{
                use super::LiveEdit;
                if !in_foreach||at(states,*cursor)?!=S||!matches!(at(states,*array)?,A|E){return Err(Error::InvalidProgram)}
                match edit{
                    LiveEdit::Set(k,v)=>{if let Some(k)=k{scalar_slot(states,*k)?;}scalar_slot(states,*v)?;},
                    LiveEdit::Remove(k)=>scalar_slot(states,*k)?,
                    LiveEdit::Snapshot(dst)=>{
                        if !is_named(*dst)||dst==array||at(states,*dst)? & !(U|A|E)!=0{return Err(Error::InvalidProgram)}
                        store(states,*dst,A)?;
                    }
                }
            },
            I::PrintR{dst,src,return_flag}=>{
                // The native renderer only borrows already verified values.
                // Its by-value snapshot must not be a direct reference cell;
                // scalar elements inside a table retain their registered links.
                let kind=at(states,*src)?;
                if kind==0 || kind&!(S|A|E|N)!=0{return Err(Error::InvalidProgram);}
                if let Some(flag)=return_flag{
                    if at(states,*flag)?!=S{return Err(Error::InvalidProgram);}
                }
                // Both boolean success and returned bytes are scalar. The
                // existing store proof forbids changing a table cell to one.
                store(states,*dst,S)?;
            },
            I::TypeInspect{op:super::TypeOperation::ClassVars|super::TypeOperation::Keys|super::TypeOperation::Values|super::TypeOperation::FirstValue,..}=>return Err(Error::InvalidProgram),
            I::TypeInspect{dst,src,..}=>{
                // Read any already admitted scalar or table shape, without
                // duplicating ownership or changing a reference-cell class.
                let kind = at(states,*src)?;
                if kind == 0 || kind & U != 0 { return Err(Error::InvalidProgram); }
                store(states,*dst,S)?;
            },
            I::InstanceOf{dst,src,..}|I::GetClass{dst,src}=>{
                scalar_slot(states,*src)?;
                store(states,*dst,S)?;
            },
            I::StringCompare{dst,left,right,length,..}=>{
                scalar_slot(states,*left)?;
                scalar_slot(states,*right)?;
                if let Some(length)=length { scalar_slot(states,*length)?; }
                store(states,*dst,S)?;
            },
            I::StringRepeat{dst,src,times}=>{scalar_slot(states,*src)?;scalar_slot(states,*times)?;store(states,*dst,S)?;},
            I::Interpolate{dst,parts}=>{
                for &part in parts { scalar_slot(states,part)?; }
                store(states,*dst,S)?;
            },
            I::Presence{dst,src,..}=>{at(states,*src)?;store(states,*dst,S)?;},
            I::NullsafeCheck{dst,src}=>{let kind=at(states,*src)?;if kind==0||kind&U!=0{return Err(Error::InvalidProgram);}store(states,*dst,S)?;},
            I::Clear{slot}=>bind_state(states,*slot,U)?,
            I::Emit{src}=>scalar_slot(states,*src)?,
            I::Return{src}=>{
                let k=at(states,*src)?;let kind=if allow_array_return&&k==N{N}else if allow_array_return&&array_kind(k){A}else{scalar_slot(states,*src)?;S};
                if summary.result!=0&&summary.result!=kind{return Err(Error::InvalidProgram);}
                summary.result=kind;
            },
            _=>return Err(Error::InvalidProgram),
        }
    Ok(true)
}
// Check the instruction family even in unreachable blocks. Operand bounds are
// independently checked by the existing IR verifier; compiler operands are generated.
fn supported(i:&I,nested:bool)->bool{match i{
    I::Const{value,..}=>scalar(value),
    I::Sequence{op,..}=>op.searches_values(),
    I::DimensionAssign{property,parents,..}=>property.is_none()&&(parents.is_empty()||(nested&&parents.len()==1)),
    I::ElementPathAlias{..}|I::ElementPathBind{..}|I::ElementPathGet{..}=>nested,
    I::ArrayPathSet{parents,..}=>nested&&parents.len()==1,
    I::ArrayPathUnset{keys,..}=>nested&&keys.len()==2,
    I::ForeachRefStart{..}|I::ForeachRefNext{..}|I::ForeachRefEnd{..}|I::ForeachValueStart{..}|I::ForeachValueNext{..}|I::ForeachValueEnd{..}|I::ArrayNew{..}|I::IntegerRange{..}|I::Copy{..}|I::MoveTemporary{..}|I::BindAlias{..}|I::ElementAlias{..}|I::ElementBind{..}
    |I::ArraySet{..}|I::ArrayGet{..}|I::QuietArrayGet{..}|I::ArrayUnset{..}|I::ArrayCount{..}
    |I::Binary{..}|I::IntDiv{..}|I::Unary{..}|I::Cast{..}|I::Truth{..}|I::Presence{..}|I::NullsafeCheck{..}|I::ErrorReporting{..}|I::StringLength{..}|I::StringRepeat{..}|I::Bin2Hex{..}|I::StringCompare{..}|I::InstanceOf{..}|I::GetClass{..}|I::TypeInspect{..}|I::VarDump{..}|I::LiveEdit{..}|I::PrintR{..}|I::Interpolate{..}|I::Clear{..}|I::Emit{..}
    |I::Call{..}|I::Return{..}|I::Jump{..}|I::JumpIfFalse{..}|I::UnhandledMatch|I::MatchFailure{..}=>true,
    _=>false,
}}
/// The closed flat domain permits scalar element cells and disjoint table
/// root cells, plus semantic named array owners. Join by union, reject any operation invalid for a possible
/// incoming kind. Revisit changed states until a fixed point (including backedges).
/// No runtime graph scan. Both storage and work of this analysis are bounded.
#[derive(Default)]
struct Summary{result:u8,blocked:bool}

pub(crate) fn validate_module_domain(code:&[I],count:usize,variables:Option<&[(&[u8],usize)]>,functions:&[Function],function_variables:Option<&[Vec<(&[u8],usize)>]>,pending_call_copies:bool,remaining:&mut usize)->Result<Vec<bool>,Error>{
    if functions.len()>super::MAX_FUNCTIONS || function_variables.is_some_and(|v|v.len()!=functions.len()){return Err(Error::InvalidProgram);}
    for f in functions {
        if f.params>f.slots || f.params>super::MAX_ARGS{return Err(Error::InvalidProgram);}
    }
    let nested=has_nested_paths(code,functions);
    // Preserve the scalar-return fast proof and its ordering for existing
    // programs. A scalar assumption is valid only if all bodies prove it.
    // An unsuccessful attempt consumes the same shared work budget.
    let attempt=(||->Result<(),Error>{
        let mut shapes=filled(functions.len(),[0u8;super::MAX_ARGS])?;
        let mut done=filled(functions.len(),false)?;
        let returns=filled(functions.len(),S)?;
        validate_domain(code,count,variables,functions,&[],&mut shapes,&returns,false,true,pending_call_copies,nested,remaining)?;
        for _ in 0..functions.len(){
            let index=(0..functions.len()).find(|&i|!done[i]&&shapes[i][..functions[i].params].iter().all(|k|*k!=0))
                .or_else(||done.iter().position(|b|!*b)).ok_or(Error::InvalidProgram)?;
            let f=&functions[index];
            default_params(&mut shapes[index],f);
            let params=shapes[index];
            let names=function_variables.map(|v|v[index].as_slice());
            let _=validate_domain(&f.code,f.slots,names,functions,&params[..f.params],&mut shapes,&returns,false,true,pending_call_copies,nested,remaining)?;
            done[index]=true;
        }
        Ok(())
    })();
    match attempt{
        Ok(())=>return filled(functions.len(),false),
        Err(Error::InvalidProgram)=>{},
        Err(e)=>return Err(e),
    }
    let mut shapes=filled(functions.len(),[0u8;super::MAX_ARGS])?;
    let mut returns=filled(functions.len(),0u8)?;
    // Each productive round fixes at least one of the bounded parameter or
    // return entries. CFG joins remain unions, never speculative narrowing.
    // Recursive SCCs need a reachable base return to establish a shape;
    // unresolved result cycles are deliberately outside this extension.
    loop {
        let before=known(&shapes,&returns,remaining)?;
        let mut blocked=validate_domain(code,count,variables,functions,&[],&mut shapes,&returns,false,false,pending_call_copies,nested,remaining)?.blocked;
        for (index,f) in functions.iter().enumerate(){
            if shapes[index][..f.params].contains(&0){continue;}
            let params=shapes[index];
            let names=function_variables.map(|v|v[index].as_slice());
            let summary=validate_domain(&f.code,f.slots,names,functions,&params[..f.params],&mut shapes,&returns,true,false,pending_call_copies,nested,remaining)?;
            blocked|=summary.blocked;
            if summary.result!=0 {
                if returns[index]!=0&&returns[index]!=summary.result{return Err(Error::InvalidProgram);}
                returns[index]=summary.result;
            }else if !summary.blocked&&returns[index]==0{
                // A body with no successful Return has no table result.
                // Scalar is sufficient for conservative analysis of callers.
                returns[index]=S;
            }
        }
        if known(&shapes,&returns,remaining)?!=before{continue;}
        if blocked{return Err(Error::InvalidProgram);}
        // As in the previous domain, validate even uncalled bodies with
        // unknown parameter shapes defaulted to scalar. Never infer a shape
        // from caller output expectations alone.
        if let Some(index)=(0..functions.len()).find(|&i|shapes[i][..functions[i].params].contains(&0)){
            default_params(&mut shapes[index],&functions[index]);continue;
        }
        if returns.contains(&0)||!returns.iter().copied().any(table_return){return Err(Error::InvalidProgram);}
        let mut result=filled(returns.len(),false)?;
        for (dst,kind) in result.iter_mut().zip(returns){*dst=table_return(kind);}
        return Ok(result);
    }
}
fn default_params(shape:&mut [u8;super::MAX_ARGS],f:&Function){
    for (i,k) in shape[..f.params].iter_mut().enumerate(){
        if *k==0{*k=if f.ref_mask & (1u32<<i)!=0{R}else{S};}
    }
}
fn known(shapes:&[[u8;super::MAX_ARGS]],returns:&[u8],remaining:&mut usize)->Result<usize,Error>{
    let cost=shapes.len().checked_mul(super::MAX_ARGS+1).ok_or(Error::ResourceLimit)?;
    *remaining=remaining.checked_sub(cost).ok_or(Error::ResourceLimit)?;
    Ok(shapes.iter().flatten().filter(|&&k|k!=0).count()+returns.iter().filter(|&&k|k!=0).count())
}
fn validate_domain(code:&[I],count:usize,variables:Option<&[(&[u8],usize)]>,functions:&[Function],params:&[u8],shapes:&mut [[u8;super::MAX_ARGS]],returns:&[u8],allow_array_return:bool,legacy_linear:bool,pending_call_copies:bool,nested:bool,remaining:&mut usize)->Result<Summary,Error>{
    if code.is_empty()||count==0{return Err(Error::InvalidProgram);}
    let regions=foreach_ref::validate_regions(code,count,params.len(),variables,remaining)?;
    let in_foreach=|pc:usize|regions.get(pc).is_some_and(|r|r.is_some());
    let mut named=filled(if variables.is_some(){count}else{0},false)?;
    if let Some(vars)=variables {for (_,s) in vars {*named.get_mut(*s).ok_or(Error::InvalidSlot)?=true;}}
    let is_named=|s:usize| variables.is_none() || named.get(s).copied()==Some(true);
    let mut argument=filled(count,false)?;
    let mut call_result=filled(if pending_call_copies&&variables.is_some()&&returns.iter().copied().any(table_return){count}else{0},false)?;
    let mut summary=Summary::default();
    for (pc,i) in code.iter().enumerate(){
        *remaining=remaining.checked_sub(1).ok_or(Error::ResourceLimit)?;
        if !supported(i,nested){return Err(Error::InvalidProgram);}
        if let I::Call{dst,function,args}=i {
            let f=functions.get(*function).ok_or(Error::InvalidFunction)?;
            if args.len()!=f.params{return Err(Error::InvalidProgram);}
            if variables.is_some()&&table_return(returns[*function]){
                if is_named(*dst){return Err(Error::InvalidProgram);}
                if pending_call_copies{*call_result.get_mut(*dst).ok_or(Error::InvalidSlot)?=true;}
            }
            for (index,arg) in args.iter().enumerate(){
                if arg==dst || args[..index].contains(arg) || (variables.is_some()&&is_named(*arg)) ||
                    !matches!(code.get(pc+1+index),Some(I::Clear{slot}) if slot==arg){return Err(Error::InvalidProgram);}
                *argument.get_mut(*arg).ok_or(Error::InvalidSlot)?=true;
            }
        }
        if let I::VarDump{args}|I::Sequence{args,..}=i{
            for (n,&arg) in args.iter().enumerate(){
                if (variables.is_some()&&is_named(arg)) || !matches!(code.get(pc+1+n),Some(I::Clear{slot}) if *slot==arg){return Err(Error::InvalidProgram)}
                *argument.get_mut(arg).ok_or(Error::InvalidSlot)?=true;
            }
        }
        if let I::ElementBind{src,..}|I::ElementPathBind{src,..}=i{
            if matches!(code.get(pc.wrapping_sub(1)),Some(I::ElementAlias{dst,..}|I::ElementPathAlias{dst,..}) if dst==src) &&
                matches!(code.get(pc+1),Some(I::Clear{slot}) if slot==src){
                *argument.get_mut(*src).ok_or(Error::InvalidSlot)?=true;
            }
        }
        if let I::PrintR{dst,src,return_flag}=i {
            // Treat the value snapshot as a short-lived semantic owner, just
            // as for a by-value Call argument. Require independent operands
            // and exact cleanup even in dead IR; do not admit arbitrary
            // anonymous table owners or relax the closed foreach regions.
            if src==dst || (variables.is_some()&&is_named(*src))
                || !matches!(code.get(pc+1),Some(I::Clear{slot}) if slot==src){
                return Err(Error::InvalidProgram);
            }
            if let Some(flag)=return_flag {
                if flag==src || flag==dst || (variables.is_some()&&is_named(*flag))
                    || !matches!(code.get(pc+2),Some(I::Clear{slot}) if slot==flag){
                    return Err(Error::InvalidProgram);
                }
            }
            *argument.get_mut(*src).ok_or(Error::InvalidSlot)?=true;
        }
    }
    let is_argument=|s:usize|argument.get(s).copied()==Some(true);
    let is_call_result=|s:usize|call_result.get(s).copied()==Some(true);
    let mut state=filled(count,U)?;
    state.get_mut(..params.len()).ok_or(Error::InvalidProgram)?.copy_from_slice(params);
    if !code.iter().any(|i|matches!(i,I::Jump{..}|I::JumpIfFalse{..}|I::ForeachRefNext{..}|I::ForeachValueNext{..})){
        for (pc,i) in code.iter().enumerate() {
            if !transfer(i,&mut state,&is_named,variables.is_some(),&is_argument,&is_call_result,functions,shapes,returns,allow_array_return,nested,code.get(pc+1),in_foreach(pc),&mut summary)? || (!legacy_linear&&matches!(i,I::Return{..}|I::UnhandledMatch|I::MatchFailure{..})){break;}
        }
        return Ok(summary);
    }
    let size=code.len().checked_mul(count).ok_or(Error::ResourceLimit)?;
    if size>MAX_STATE_BYTES{return Err(Error::ResourceLimit);}
    let mut incoming=filled(size,0u8)?;incoming[..count].copy_from_slice(&state);
    let mut queued=filled(code.len(),false)?;queued[0]=true;
    let mut pending=std::collections::VecDeque::new();pending.try_reserve_exact(code.len()).map_err(|_|Error::ResourceLimit)?;pending.push_back(0usize);
    while let Some(pc)=pending.pop_front(){
        queued[pc]=false;
        *remaining=remaining.checked_sub(count.checked_mul(3).and_then(|n|n.checked_add(1)).ok_or(Error::ResourceLimit)?).ok_or(Error::ResourceLimit)?;
        state.copy_from_slice(&incoming[pc*count..(pc+1)*count]);
        if !transfer(&code[pc],&mut state,&is_named,variables.is_some(),&is_argument,&is_call_result,functions,shapes,returns,allow_array_return,nested,code.get(pc+1),in_foreach(pc),&mut summary)?{continue;}
        let successors=match &code[pc]{
            I::Return{..}|I::UnhandledMatch|I::MatchFailure{..}=>[None,None],
            I::Jump{target}=>[Some(*target),None],
            I::JumpIfFalse{target,..}|I::ForeachRefNext{end:target,..}|I::ForeachValueNext{end:target,..}=>[Some(pc+1),Some(*target)],
            _=>[Some(pc+1),None],
        };
        for next in successors.into_iter().flatten(){
            if next>=code.len(){return Err(Error::InvalidTarget);}
            let mut changed=false;
            if matches!(&code[pc],I::ForeachRefNext{end,..}|I::ForeachValueNext{end,..} if *end==next){
                // Read the pre-fetch row; never manufacture a binding on the
                // empty/exhausted edge. The structurally verified end != pc.
                for s in 0..count{
                    let kind=incoming[pc*count+s];let dest=&mut incoming[next*count+s];
                    let merged=*dest|kind;changed|=merged!=*dest;*dest=merged;
                }
            }else{
                for (dest,kind) in incoming[next*count..(next+1)*count].iter_mut().zip(&state){
                    let merged=*dest|*kind;changed|=merged!=*dest;*dest=merged;
                }
            }
            if changed&&!queued[next]{queued[next]=true;pending.push_back(next);}
        }
    }
    Ok(summary)
}
fn cow_error(e:RegisteredCowError)->Error{match e{
    RegisteredCowError::Heap(e)=>Error::Heap(e),RegisteredCowError::Data(e)=>Error::Data(e),
    _=>Error::InvalidProgram,
}}
fn link_error(e:TableLinkError)->Error{match e{TableLinkError::Heap(e)=>Error::Heap(e),TableLinkError::Data(e)=>Error::Data(e)}}
// R4: a deliberately narrow exclusive overwrite after a charged COW
// collapse. These are logical work units, not allocated bytes or CPU cycles.
// Keep a conservative fixed allowance for the bounded predicate, the physical
// postcondition and the existing integer-slot update (ordinary exclusive
// replacement has a unit charge). No block allocation is charged away unless
// the already charged COW has actually materialized the destination block.
const SINGLETON_WRITE_WORK:usize=32;
fn charge_units(remaining:&mut usize,units:usize)->Result<(),Error>{
    *remaining=remaining.checked_sub(units).ok_or(Error::ResourceLimit)?;Ok(())
}
fn charge(remaining:&mut usize,key:Option<&ArrayKey>,table:&PhpArray)->Result<(),Error>{
    let bytes=key.and_then(ArrayKey::as_bytes).map_or(0,|b|b.len());
    let units=bytes.checked_mul(8).and_then(|n|n.checked_add(if table.segment_count().is_some(){256}else{1})).ok_or(Error::ResourceLimit)?;
    charge_units(remaining,units)
}
// No extra logical table for exclusive storage. Only a shared, linked table
// must use the semantic copy policy; binding also budgets the first split.
fn prepare(heap:&Heap,a:&PhpArray,remaining:&mut usize,binding:bool)->Result<Option<PhpArray>,Error>{
    if a.unique_table()||(!binding&&a.registered_link_layout().0==0){return Ok(None);}
    Ok(Some(heap.duplicate_flat_vm_table(a,remaining).map_err(cow_error)?))
}
fn existing_reference(a:&PhpArray,k:&ArrayKey)->Result<Option<ReferenceId>,Error>{
    match (a.get(k),a.registered_element(k)) {
        (Some(Value::Reference(id)),Some(r)) if *id==r=>Ok(Some(r)),
        (Some(Value::Reference(_)),_)|(_,Some(_))=>Err(Error::InvalidProgram),
        _=>Ok(None),
    }
}
// A register can own a table directly or name a disjoint root cell. Move the
// owner (not its contents) out of the cell for one non-reentrant operation.
// The cell is restored even on Result::Err; no GC or frame transition occurs
// while it is vacant. The closed analysis excludes root cells as elements.
// Not a general heap transaction and not suitable for callbacks/destructors.
pub(super) fn with_table<T>(heap:&mut Heap,slots:&mut PackedValues,root:usize,
    operation:impl FnOnce(&mut Heap,&mut PhpArray)->Result<T,Error>)->Result<T,Error>{
    let target=slots.get_mut(root).ok_or(Error::InvalidSlot)?;
    match target {
        Value::Array(a)=>operation(heap,a),
        Value::Reference(id)=>{
            let id=*id;
            let payload=heap.reference_value_mut(id)?;
            let mut a=match std::mem::replace(payload,Value::Undefined){
                Value::Array(a)=>a,other=>{*payload=other;return Err(Error::InvalidProgram);}
            };
            let result=operation(heap,&mut a);
            *heap.reference_value_mut(id)?=Value::Array(a);
            result
        },
        _=>Err(Error::InvalidProgram),
    }
}
pub(super) fn bind(heap:&mut Heap,a:&mut PhpArray,k:ArrayKey,remaining:&mut usize)->Result<ReferenceId,Error>{
    charge(remaining,Some(&k),a)?;
    let mut next=prepare(heap,a,remaining,true)?;
    let target=match &mut next {Some(t)=>t,None=>&mut *a};
    let id=if let Some(id)=existing_reference(target,&k)? {
        id
    }else{
        let null=Value::Null;
        let payload=target.get(&k).unwrap_or(&null);
        if !scalar(payload){return Err(Error::UnsupportedValue);}
        let id=heap.reference_for(payload)?;
        let _=heap.bind_table_element(target,k,id).map_err(link_error)?;
        id
    };
    if let Some(t)=next{*a=t;}
    Ok(id)
}
pub(super) fn bind_to(heap:&mut Heap,a:&mut PhpArray,k:ArrayKey,id:ReferenceId,remaining:&mut usize)->Result<(),Error>{
    charge(remaining,Some(&k),a)?;
    let mut next=prepare(heap,a,remaining,true)?;
    let target=match &mut next {Some(t)=>t,None=>&mut *a};
    let _=existing_reference(target,&k)?;
    let _=heap.bind_table_element(target,k,id).map_err(link_error)?;
    if let Some(t)=next{*a=t;}
    Ok(())
}
// Only a shared, one-entry segmented table, integer key zero, integer RHS,
// one registered singleton integer cell. The predicate is a cost hint, never
// authority to accept a cell: prepare still performs all registered-COW checks.
// No ledger lookup or traversal is added by the hint. A failed hint takes the
// unchanged full-charge path. The source ledger capacity is still charged in
// full by registered COW; this small-capacity check only narrows eligibility.
fn singleton_int_overwrite(heap:&Heap,a:&PhpArray,k:Option<&ArrayKey>,v:&Value)->bool{
    if !matches!(v,Value::Int(_)) || k.and_then(ArrayKey::as_int)!=Some(0)
        || a.segment_count()!=Some(1) || a.len()!=1 || a.unique_table(){return false;}
    let (links,capacity)=a.registered_link_layout();
    if links!=1||capacity>16{return false;}
    let Some(raw @ Value::Reference(id))=a.get(&ArrayKey::int(0)) else{return false;};
    heap.direct_reference_links(*id).is_ok_and(|n|n.total()==0)
        && heap.tracked_table_element_links(*id)==Ok(1)
        && heap.dereference(raw).is_ok_and(|p|matches!(p,Value::Int(_)))
}
// A newly materialized table has no external directory owners. For the one
// block case, no shared block at the matching position plus the collapsed
// integer entry and empty ledger prove that set(0, Int) cannot allocate,
// copy a block, grow the directory, promote or remove a registered token.
// This proof is specific to the audited registered COW implementation and
// must remain true for an integrated C02 delta. No GC/callback between steps.
fn singleton_overwrite_materialized(source:&PhpArray,target:&PhpArray)->bool{
    target.unique_table() && target.segment_count()==Some(1) && target.len()==1
        && source.shared_segments(target)==Some(0)
        && target.registered_link_layout()==(0,0)
        && matches!(target.get(&ArrayKey::int(0)),Some(Value::Int(_)))
}
pub(super) fn assign(heap:&mut Heap,a:&mut PhpArray,k:Option<ArrayKey>,v:Value,remaining:&mut usize)->Result<(),Error>{
    if !scalar(&v){return Err(Error::UnsupportedValue);}
    let singleton=singleton_int_overwrite(heap,a,k.as_ref(),&v);
    if singleton{charge_units(remaining,SINGLETON_WRITE_WORK)?;}else{charge(remaining,k.as_ref(),a)?;}
    let mut next=prepare(heap,a,remaining,false)?;
    // The complete original COW charge has already been paid. If the expected
    // physical postcondition is not obtained, charge the remainder BEFORE any
    // write-through or publication. Failure drops only the temporary copy.
    if singleton&&!next.as_ref().is_some_and(|t|singleton_overwrite_materialized(a,t)){
        charge_units(remaining,256-SINGLETON_WRITE_WORK)?;
    }
    let target=match &mut next {Some(t)=>t,None=>&mut *a};
    if let Some(key)=k {
        if let Some(id)=existing_reference(target,&key)?{heap.assign_reference(id,&v)?;}
        else{let _=target.set(key,v).map_err(|(e,_)|e)?;}
    }else{let _=target.append(v).map_err(|(e,_)|e)?;}
    if let Some(t)=next{*a=t;}
    Ok(())
}
pub(super) fn unset(heap:&Heap,a:&mut PhpArray,k:&ArrayKey,remaining:&mut usize)->Result<(),Error>{
    charge(remaining,Some(k),a)?;
    let mut next=prepare(heap,a,remaining,false)?;
    let target=match &mut next {Some(t)=>t,None=>&mut *a};
    let _=target.remove(k)?;
    if let Some(t)=next{*a=t;}
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn binding_budget_rejects_before_changes(){
        let mut h=Heap::new(8,4,4096);let mut a=PhpArray::new(4);a.append(Value::Int(3)).unwrap();
        let mut left=0;assert_eq!(bind(&mut h,&mut a,ArrayKey::int(0),&mut left),Err(Error::ResourceLimit));
        assert!(matches!(a.get(&ArrayKey::int(0)),Some(Value::Int(3))));assert_eq!(h.live_slots(),0);
    }
    #[test] fn shared_copy_budget_preserves_original(){
        let mut h=Heap::new(8,4,4096);let mut a=PhpArray::new(4);a.append(Value::Int(3)).unwrap();
        let mut left=4096;let id=bind(&mut h,&mut a,ArrayKey::int(0),&mut left).unwrap();let mut b=a.share();
        let mut tiny=1;assert_eq!(assign(&mut h,&mut b,Some(ArrayKey::int(0)),Value::Int(4),&mut tiny),Err(Error::Heap(crate::HeapError::WorkLimit)));
        assert!(a.shares_storage(&b));assert_eq!(h.tracked_table_element_links(id).unwrap(),1);
    }
    #[test] fn root_loan_preserves_unique_owner_and_restores_on_failure(){
        for segmented in [false,true]{
            let mut h=Heap::new(16,4,4096);
            let mut a=if segmented{PhpArray::new_segmented(1)}else{PhpArray::new(1)};
            a.append(Value::Int(3)).unwrap();
            let id=h.reference_flat_vm_table(&a).unwrap();drop(a);
            let mut slots=PackedValues::undefined_slots(1).unwrap();
            let mut bindings=0;
            super::super::replace_binding(&mut h,&mut slots,&mut bindings,0,Value::Reference(id),true).unwrap();
            let mut left=4096;
            with_table(&mut h,&mut slots,0,|heap,table|{
                assert!(table.unique_table());
                assign(heap,table,Some(ArrayKey::int(0)),Value::Int(7),&mut left)
            }).unwrap();
            let mut left=0;
            assert_eq!(with_table(&mut h,&mut slots,0,|heap,table|assign(heap,table,None,Value::Int(9),&mut left)),Err(Error::ResourceLimit));
            let mut left=4096;
            assert_eq!(with_table(&mut h,&mut slots,0,|heap,table|assign(heap,table,None,Value::Int(9),&mut left)),Err(Error::Data(crate::DataError::LimitExceeded)));
            let Value::Array(a)=h.dereference(slots.get(0).unwrap()).unwrap() else{panic!("root table")};
            assert!(a.unique_table());assert_eq!(a.len(),1);assert!(matches!(a.get(&ArrayKey::int(0)),Some(Value::Int(7))));
            assert_eq!(h.direct_reference_links(id).unwrap().registers(),1);
        }
    }
    #[test] fn root_loan_failed_shared_cow_keeps_links(){
        for segmented in [false,true]{
            let mut h=Heap::new(16,4,4096);
            let mut a=if segmented{PhpArray::new_segmented(4)}else{PhpArray::new(4)};
            a.append(Value::Int(3)).unwrap();let mut left=4096;
            let element=bind(&mut h,&mut a,ArrayKey::int(0),&mut left).unwrap();
            let id=h.reference_flat_vm_table(&a).unwrap();
            let mut slots=PackedValues::undefined_slots(1).unwrap();let mut bindings=0;
            super::super::replace_binding(&mut h,&mut slots,&mut bindings,0,Value::Reference(id),true).unwrap();
            let mut tiny=if segmented{256}else{1};
            assert_eq!(with_table(&mut h,&mut slots,0,|heap,table|assign(heap,table,Some(ArrayKey::int(0)),Value::Int(9),&mut tiny)),Err(Error::Heap(crate::HeapError::WorkLimit)));
            let Value::Array(current)=h.dereference(slots.get(0).unwrap()).unwrap() else{panic!("root table")};
            assert!(a.shares_storage(current));assert_eq!(h.tracked_table_element_links(element).unwrap(),1);
            assert!(matches!(h.dereference(current.get(&ArrayKey::int(0)).unwrap()).unwrap(),Value::Int(3)));
        }
    }
    #[test] fn last_root_binding_retires_table_not_element(){
        let mut h=Heap::new(16,4,4096);let mut a=PhpArray::new(4);
        a.append(Value::Int(3)).unwrap();let mut left=4096;
        let element=bind(&mut h,&mut a,ArrayKey::int(0),&mut left).unwrap();
        let id=h.reference_flat_vm_table(&a).unwrap();drop(a);
        let mut slots=PackedValues::undefined_slots(3).unwrap();let mut bindings=0;
        for (slot,cell) in [(0,id),(1,id),(2,element)]{super::super::replace_binding(&mut h,&mut slots,&mut bindings,slot,Value::Reference(cell),true).unwrap();}
        super::super::replace_binding(&mut h,&mut slots,&mut bindings,0,Value::Undefined,true).unwrap();
        assert_eq!(h.tracked_table_element_links(element).unwrap(),1);
        super::super::replace_binding(&mut h,&mut slots,&mut bindings,1,Value::Undefined,true).unwrap();
        assert_eq!(h.direct_reference_links(id),Err(crate::HeapError::Stale));
        assert_eq!(h.tracked_table_element_links(element).unwrap(),0);
        assert_eq!(h.direct_reference_links(element).unwrap().registers(),1);
        assert!(matches!(h.dereference(slots.get(2).unwrap()).unwrap(),Value::Int(3)));
    }

    #[test] fn r4_singleton_budget_exact_and_one_short(){
        for delta in [0usize,1]{
            let mut h=Heap::new(16,4,4096);
            let mut a=PhpArray::new_segmented(600);a.append(Value::Int(3)).unwrap();
            let mut left=4096;let id=bind(&mut h,&mut a,ArrayKey::int(0),&mut left).unwrap();
            let (_,capacity)=a.registered_link_layout();
            let cost=SINGLETON_WRITE_WORK+1+4+capacity+256;
            let mut b=a.share();let mut remaining=cost-delta;
            assert!(singleton_int_overwrite(&h,&a,Some(&ArrayKey::int(0)),&Value::Int(9)));
            let result=assign(&mut h,&mut b,Some(ArrayKey::int(0)),Value::Int(9),&mut remaining);
            if delta==0{
                assert_eq!(result,Ok(()));assert_eq!(remaining,0);
                assert!(!a.shares_storage(&b));assert_eq!(a.shared_segments(&b),Some(0));
                assert_eq!(b.registered_link_layout(),(0,0));
                assert!(matches!(b.get(&ArrayKey::int(0)),Some(Value::Int(9))));
            }else{
                assert_eq!(result,Err(Error::Heap(crate::HeapError::WorkLimit)));
                assert!(a.shares_storage(&b));assert_eq!(b.registered_link_layout(),a.registered_link_layout());
            }
            assert_eq!(h.tracked_table_element_links(id).unwrap(),1);
            assert!(matches!(h.dereference(a.get(&ArrayKey::int(0)).unwrap()).unwrap(),Value::Int(3)));
        }
    }
    #[test] fn r4_active_reference_uses_full_charge(){
        let mut h=Heap::new(16,4,4096);
        let mut a=PhpArray::new_segmented(600);a.append(Value::Int(3)).unwrap();
        let mut left=4096;let id=bind(&mut h,&mut a,ArrayKey::int(0),&mut left).unwrap();
        let root=h.root(&Value::Reference(id)).unwrap();let mut b=a.share();
        let cost=256+1+4+a.registered_link_layout().1;
        assert!(!singleton_int_overwrite(&h,&a,Some(&ArrayKey::int(0)),&Value::Int(9)));
        let mut short=cost-1;
        assert_eq!(assign(&mut h,&mut b,Some(ArrayKey::int(0)),Value::Int(9),&mut short),Err(Error::Heap(crate::HeapError::WorkLimit)));
        assert!(a.shares_storage(&b));assert_eq!(h.tracked_table_element_links(id).unwrap(),1);
        let mut exact=cost;assign(&mut h,&mut b,Some(ArrayKey::int(0)),Value::Int(9),&mut exact).unwrap();
        assert_eq!(exact,0);assert_eq!(h.tracked_table_element_links(id).unwrap(),2);
        assert!(matches!(h.read_root(root).unwrap(),Value::Int(9)));
    }
    #[test] fn r4_exclusive_directory_shared_block_keeps_full_charge(){
        let mut h=Heap::new(16,4,65536);let mut a=PhpArray::new_segmented(600);
        for i in 0..257{a.append(Value::Int(i)).unwrap();}
        let mut left=65536;let id=bind(&mut h,&mut a,ArrayKey::int(0),&mut left).unwrap();
        let mut b=h.duplicate_flat_vm_table(&a,&mut left).unwrap();
        assert!(b.unique_table());assert_eq!(a.shared_segments(&b),Some(1));
        let mut short=255;assert_eq!(assign(&mut h,&mut b,Some(ArrayKey::int(256)),Value::Int(9),&mut short),Err(Error::ResourceLimit));
        assert_eq!(a.shared_segments(&b),Some(1));
        let mut exact=256;assign(&mut h,&mut b,Some(ArrayKey::int(256)),Value::Int(9),&mut exact).unwrap();
        assert_eq!(exact,0);assert_eq!(a.shared_segments(&b),Some(0));
        assert!(matches!(a.get(&ArrayKey::int(256)),Some(Value::Int(256))));
        assert_eq!(h.tracked_table_element_links(id).unwrap(),1);
    }
    #[test] fn r4_binary_promotion_append_unset_keep_existing_charges(){
        let mut h=Heap::new(16,4,65536);let mut a=PhpArray::new_segmented(600);
        a.append(Value::Int(3)).unwrap();let k=ArrayKey::bytes(b"a\0b");
        let mut short=256+24-1;
        assert_eq!(assign(&mut h,&mut a,Some(k.clone()),Value::Int(7),&mut short),Err(Error::ResourceLimit));
        assert_eq!(a.segment_count(),Some(1));assert_eq!(a.len(),1);
        let mut exact=256+24;assign(&mut h,&mut a,Some(k.clone()),Value::Int(7),&mut exact).unwrap();
        assert_eq!(exact,0);assert_eq!(a.segment_count(),None);
        let mut exact=25;unset(&h,&mut a,&k,&mut exact).unwrap();assert_eq!(exact,0);
        let mut exact=1;assign(&mut h,&mut a,None,Value::Int(8),&mut exact).unwrap();
        assert_eq!(exact,0);assert!(matches!(a.get(&ArrayKey::int(1)),Some(Value::Int(8))));
    }
    #[test] fn r4_packed_and_exclusive_segmented_not_eligible(){
        for segmented in [false,true]{
            let mut h=Heap::new(16,4,4096);let mut a=if segmented{PhpArray::new_segmented(600)}else{PhpArray::new(600)};
            a.append(Value::Int(3)).unwrap();let mut left=4096;let id=bind(&mut h,&mut a,ArrayKey::int(0),&mut left).unwrap();
            assert!(!singleton_int_overwrite(&h,&a,Some(&ArrayKey::int(0)),&Value::Int(9)));
            let cost=if segmented{256}else{1};let mut exact=cost;
            assign(&mut h,&mut a,Some(ArrayKey::int(0)),Value::Int(4),&mut exact).unwrap();assert_eq!(exact,0);
            assert_eq!(h.tracked_table_element_links(id).unwrap(),1);
            if !segmented{
                let mut b=a.share();let mut exact=1+1+4+a.registered_link_layout().1+1;
                assign(&mut h,&mut b,Some(ArrayKey::int(0)),Value::Int(9),&mut exact).unwrap();assert_eq!(exact,0);
                assert!(matches!(b.get(&ArrayKey::int(0)),Some(Value::Int(9))));
            }
        }
    }

}
