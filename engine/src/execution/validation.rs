use super::*;

/// Validate the entire instruction slice (including unreachable instructions), before allocating slots.
pub(super) fn validate(program: &[Instruction], slots: usize, limits: Limits, functions: &[Function], classes: &[Class], frame: Option<&Function>, linked:bool) -> Result<(bool, bool, bool), Error> {
    if program.is_empty() { return Err(Error::InvalidProgram); }
    if slots > limits.slots || program.len() > limits.instructions { return Err(Error::ResourceLimit); }
    let slot = |s| if s < slots { Ok(()) } else { Err(Error::InvalidSlot) };
    let parameter_entries = program.iter().take_while(|instruction| matches!(instruction,
        Instruction::VerifyParameter { .. } | Instruction::VerifyGeneralParameter { .. })).count();
    let target = |t| if t >= parameter_entries && t < program.len() { Ok(()) } else { Err(Error::InvalidTarget) };
    let mut element_domain=false;
    let mut has_handlers = false;
    let mut has_finally = false;
    let mut last_parameter = None;
    let mut silence_depth=0usize;
    for (pc, i) in program.iter().enumerate() { match i {
        Instruction::ElementPathAlias { dst,array,parent,key } | Instruction::ElementPathGet { dst,array,parent,key,.. } => {
            slot(*dst)?;slot(*array)?;slot(*parent)?;slot(*key)?;
            if dst==array || array==parent || array==key || dst==parent || dst==key{return Err(Error::InvalidProgram);}
            element_domain=true;
        },
        Instruction::ElementPathBind { array,parent,key,src } => {
            slot(*array)?;slot(*parent)?;slot(*key)?;slot(*src)?;
            if array==src || array==parent || array==key{return Err(Error::InvalidProgram);}
            element_domain=true;
        },
        Instruction::ElementBind { array,key,src } => {slot(*array)?;slot(*key)?;slot(*src)?;if array==src{return Err(Error::InvalidProgram);}element_domain=true;},
        Instruction::ElementAlias { dst, array, key } => {slot(*dst)?;slot(*array)?;slot(*key)?;if dst==array{return Err(Error::InvalidProgram);}element_domain=true;},
        Instruction::BindGlobal { dst, root } => {
            if !linked || *root>=limits.slots {return Err(Error::InvalidProgram)}
            slot(*dst)?;
        },
        Instruction::BindAlias { dst, src } => { slot(*dst)?; slot(*src)?; },
        Instruction::ObjectNew { dst } => slot(*dst)?,
        Instruction::ErrorExceptionNew{dst,args}=>{
            if !linked{return Err(Error::InvalidProgram);}
            slot(*dst)?;
            for arg in args.iter().flatten(){slot(*arg)?;}
        },
        Instruction::ThrowableNew { dst, args, .. } => {
            slot(*dst)?;
            for arg in args.iter().flatten() { slot(*arg)?; }
        },
        Instruction::Throw { src } => slot(*src)?,
        Instruction::BindClosure{dst,closure,object,scope,..}=>{
            if !linked{return Err(Error::InvalidProgram)}
            slot(*dst)?;slot(*closure)?;slot(*object)?;if let Some(s)=scope{slot(*s)?;}
        },
        Instruction::MissingMethod{receiver,name}=>{
            slot(*receiver)?;
            if !linked || name.len()>MAX_CLASS_NAME || name.len()>limits.string_bytes {return Err(Error::InvalidProgram);}
        },
        Instruction::StaticConstructorFault { message } => {
            if message.as_ref().is_some_and(|message| message.len() > limits.string_bytes) {
                return Err(Error::ResourceLimit);
            }
        },
        Instruction::ResolveStaticMethodName { target, name, names } => {
            slot(*target)?;
            slot(*name)?;
            if target == name { return Err(Error::InvalidProgram); }
            names.validate(limits)?;
        },
        Instruction::StaticCallArityFault => {},
        Instruction::StaticMethodAccess { function } => {
            if !linked { return Err(Error::InvalidProgram); }
            functions.get(*function).ok_or(Error::InvalidFunction)?;
        },
        Instruction::ClassNew {dst,class} => {slot(*dst)?;classes.get(*class).ok_or(Error::InvalidProgram)?;},
        Instruction::InstanceOf { dst, src, target } => {
            slot(*dst)?;
            slot(*src)?;
            if let InstanceType::User(class) = target {
                classes.get(*class).ok_or(Error::InvalidProgram)?;
            }
        },
        Instruction::PropertyUpdateGuard{object,value,name,..}=>{
            if !linked||name.len()>limits.string_bytes{return Err(Error::InvalidProgram)}
            slot(*object)?;slot(*value)?;
        },
        Instruction::ObjectVars{dst,src} | Instruction::GetClass { dst, src } | Instruction::TypeInspect { dst, src, .. } => { slot(*dst)?; slot(*src)?; },
        Instruction::PrintR { dst, src, return_flag } => {
            slot(*dst)?; slot(*src)?;
            if let Some(flag) = return_flag { slot(*flag)?; }
        },
        Instruction::MethodReceiver {dst,src,class}=>{slot(*dst)?;slot(*src)?;if dst==src{return Err(Error::InvalidProgram);}classes.get(*class).ok_or(Error::InvalidProgram)?;},
        Instruction::MethodNamedReceiver { dst, src, name } => {
            slot(*dst)?;
            slot(*src)?;
            if dst == src && !(linked && frame.is_some() && *dst==0) { return Err(Error::InvalidProgram); }
            classes::validate_method_name(name, classes, limits)?;
        },
        Instruction::CloneObject{dst,src,..}=>{
            if !linked || dst==src{return Err(Error::InvalidProgram);}
            slot(*dst)?;slot(*src)?;
        },
        Instruction::CloneCall{dst,args}|Instruction::DebugCall {dst,args} => {
            if !linked || args.len()!=1 || args[0]==*dst {return Err(Error::InvalidProgram);}
            slot(args[0])?;
            slot(*dst)?;
        },
        Instruction::MethodNamedCall { dst, name, args } => {
            slot(*dst)?;
            classes::validate_method_name(name, classes, limits)?;
            if args.is_empty() || args.len() > MAX_ARGS { return Err(Error::ArgumentCount); }
            for a in args { slot(*a)?; }
        },
        Instruction::MethodCall {dst,class,function,args} => {
            slot(*dst)?;classes.get(*class).ok_or(Error::InvalidProgram)?;
            let f=functions.get(*function).ok_or(Error::InvalidFunction)?;
            if args.is_empty() || args.len()!=f.params || args.len()>MAX_ARGS{return Err(Error::ArgumentCount);}
            for a in args {slot(*a)?;}
        },
        Instruction::ComputedRead{dst,object,key,..}=>{if !linked{return Err(Error::InvalidProgram)}slot(*dst)?;slot(*object)?;slot(*key)?;},
        Instruction::PropertyGet { dst, object, name } | Instruction::QuietPropertyGet { dst, object, name, .. } | Instruction::PropertyAlias { dst, object, name } | Instruction::PropertyBind { object, name, src: dst } | Instruction::PropertySet { object, name, src: dst } => {
            slot(*dst)?; slot(*object)?;
            if name.len() > limits.string_bytes { return Err(Error::ResourceLimit); }
        },
        Instruction::PropertyUnset { object, name } => {
            slot(*object)?; if name.len() > limits.string_bytes { return Err(Error::ResourceLimit); }
        },
        Instruction::ExceptionHandler{dst,src}=>{
            if !linked{return Err(Error::InvalidProgram)}
            slot(*dst)?;if let Some(s)=src{slot(*s)?;}
        },
        Instruction::ShutdownRegister{args}=>{
            if !linked||args.is_empty()||args.len()>request::ARGS+1{return Err(Error::InvalidProgram)}
            for s in args{slot(*s)?;}
        },
        Instruction::RequestCall{dst,callable,args}=>{
            if !linked||frame.is_some()||args.len()!=request::ARGS{return Err(Error::InvalidProgram)}
            slot(*dst)?;slot(*callable)?;for s in args{slot(*s)?;}
        },
        Instruction::TrackDestructor{src}=>{if !linked{return Err(Error::InvalidProgram)}slot(*src)?;},
        Instruction::Drain{dst,args,..}=>{
            if !linked||args.len()!=1{return Err(Error::InvalidProgram)}
            slot(*dst)?;slot(args[0])?;
        },
        Instruction::RequestEnd{base}=>{
            if !linked||frame.is_some()||pc+1!=program.len()||pc<2||
                !matches!(program[pc-2],Instruction::RequestCall{..})||
                !matches!(program[pc-1],Instruction::Drain{shutdown:true,..}){return Err(Error::InvalidProgram)}
            slot(base.checked_add(request::ROOTS-1).ok_or(Error::InvalidSlot)?)?;
        },
        Instruction::HandlerSet{dst,src,level,..}=>{
            if !linked{return Err(Error::InvalidProgram)}
            slot(*dst)?;slot(*src)?;slot(*level)?;
        },
        Instruction::HandlerRestore{dst}=>{
            if !linked{return Err(Error::InvalidProgram)}
            slot(*dst)?;
        },
        Instruction::DiagnosticPrepare{base,..}|Instruction::DiagnosticFinish{base}=>{
            if !linked{return Err(Error::InvalidProgram)}
            slot(base.checked_add(7).ok_or(Error::InvalidSlot)?)?;
            if let Instruction::DiagnosticPrepare{src,level,..}=i{
                slot(*src)?;
                if let Some(s)=level{slot(*s)?;}
            }
        },
        Instruction::HandlerCall{dst,callable,args}|Instruction::DynamicCall { dst, callable, args } => {
            if !linked { return Err(Error::InvalidProgram); }
            slot(*dst)?;
            slot(*callable)?;
            if args.len() > MAX_ARGS { return Err(Error::ArgumentCount); }
            for arg in args { slot(*arg)?; }
        },
        Instruction::CreateClosure { dst, function, captures } => {
            if !linked { return Err(Error::InvalidProgram); }
            slot(*dst)?;
            let f = functions.get(*function).ok_or(Error::InvalidFunction)?;
            if f.ref_mask != 0 || captures.len() > MAX_ARGS { return Err(Error::InvalidProgram); }
            for (index, &(src, target, _by_reference)) in captures.iter().enumerate() {
                slot(src)?;
                if target < f.params || target >= f.slots
                    || captures[..index].iter().any(|&(_, previous, _)| previous == target) {
                    return Err(Error::InvalidProgram);
                }
            }
        },
        Instruction::DynamicArrayCall { dst, callable, arguments } => {
            if !linked { return Err(Error::InvalidProgram); }
            slot(*dst)?;
            slot(*callable)?;
            slot(*arguments)?;
        },
        Instruction::Call { dst, function, args } => {
            slot(*dst)?;
            let f = functions.get(*function).ok_or(Error::InvalidFunction)?;
            if args.len() != f.params || args.len() > MAX_ARGS { return Err(Error::ArgumentCount); }
            for a in args { slot(*a)?; }
        },
        Instruction::Const { dst, value } => {
            slot(*dst)?; if !scalar(value) { return Err(Error::UnsupportedValue); }
            if let Value::Bytes(s) = value { if s.len() > limits.string_bytes { return Err(Error::ResourceLimit); } }
        },
        Instruction::DeclareGlobalConstant { name, src } => {
            if !linked || frame.is_some() { return Err(Error::InvalidProgram); }
            slot(*src)?;
            global_constants::static_name(name, limits)?;
        },
        Instruction::ReadGlobalConstant { dst, name, fallback } => {
            if !linked { return Err(Error::InvalidProgram); }
            slot(*dst)?;
            global_constants::static_name(name, limits)?;
            if let Some(fallback) = fallback { global_constants::static_name(fallback, limits)?; }
        },
        Instruction::DefineGlobalConstant { dst, name, value, case_insensitive } => {
            if !linked { return Err(Error::InvalidProgram); }
            slot(*dst)?; slot(*name)?; slot(*value)?;
            if let Some(case_insensitive) = case_insensitive { slot(*case_insensitive)?; }
        },
        Instruction::LookupGlobalConstant { dst, name, .. } => {
            if !linked { return Err(Error::InvalidProgram); }
            slot(*dst)?; slot(*name)?;
        },
        Instruction::MoveTemporary { dst, src } => { slot(*dst)?; slot(*src)?; if dst==src {return Err(Error::InvalidProgram);} },
        Instruction::NullsafeCheck { dst, src } => { slot(*dst)?; slot(*src)?; if dst == src { return Err(Error::InvalidProgram); } },
        Instruction::Copy { dst, src } | Instruction::Cast { dst, src, .. } | Instruction::Unary { dst, src, .. } | Instruction::Truth { dst, src, .. } | Instruction::Presence { dst, src, .. } => { slot(*dst)?; slot(*src)?; },
        Instruction::Binary { dst, left, right, .. } | Instruction::IntDiv { dst, left, right } => { slot(*dst)?; slot(*left)?; slot(*right)?; },
        Instruction::Jump { target: t } => target(*t)?,
        Instruction::JumpIfFalse { src, target: t } => { slot(*src)?; target(*t)?; },
        Instruction::ParentClass{dst,src,handled}=>{
            if !linked || (*handled && src.is_some()) {return Err(Error::InvalidProgram);}
            slot(*dst)?;
            if let Some(src)=src{slot(*src)?;}
        },
        Instruction::LexicalClass{dst,owner}=>{if !linked||*owner>=classes.len(){return Err(Error::InvalidProgram);}slot(*dst)?;},
        Instruction::Relation{dst,src,rhs,..}=>{if !linked{return Err(Error::InvalidProgram);}slot(*dst)?;slot(*src)?;slot(*rhs)?;},
        Instruction::CalledClass{dst}=>{if !linked{return Err(Error::InvalidProgram);}slot(*dst)?;},
        Instruction::PrintTrace{dst,options,limit,..}=>{
            if !linked{return Err(Error::InvalidProgram)}
            slot(*dst)?;for s in [*options,*limit].into_iter().flatten(){slot(s)?;}
        }
        Instruction::FrameArgs{dst,index,count}=>{
            if !linked || (*count && index.is_some()){return Err(Error::InvalidProgram);}
            slot(*dst)?;if let Some(i)=index{slot(*i)?;}
        },
        Instruction::AliasConflict{name,line,..}=>{
            if !linked || frame.is_some() || name.len()>limits.string_bytes || *line==0{return Err(Error::InvalidProgram);}
        },
        Instruction::Deprecation{message}=>{
            if !linked || frame.is_none() || message.len()>limits.string_bytes{return Err(Error::InvalidProgram);}
        },
        Instruction::Silence{begin}=>{
            if !linked{return Err(Error::InvalidProgram)}
            if *begin{silence_depth+=1}
            else{silence_depth=silence_depth.checked_sub(1).ok_or(Error::InvalidProgram)?;}
        },
        Instruction::SpreadCheck{array,key}=>{slot(*array)?;slot(*key)?;},
        Instruction::VerifyUnpackArray { src, .. } => slot(*src)?,
        Instruction::GcControl{dst,..}=>slot(*dst)?,
        Instruction::Sequence{dst,op,args}=>{
            slot(*dst)?;
            if !op.accepts(args.len()) || args.contains(dst){return Err(Error::InvalidProgram);}
            for &arg in args{slot(arg)?;}
        },
        Instruction::ErrorReporting{dst,src} | Instruction::StringLength { dst, src } | Instruction::Bin2Hex { dst, src } => { slot(*dst)?; slot(*src)?; },
        Instruction::StringRepeat { dst, src, times } => {
            slot(*dst)?;
            slot(*src)?;
            slot(*times)?;
        },
        Instruction::StringCompare { dst, left, right, length, .. } => {
            slot(*dst)?;
            slot(*left)?;
            slot(*right)?;
            if let Some(length) = length { slot(*length)?; }
        },
        Instruction::Interpolate { dst, parts } => {
            slot(*dst)?;
            if parts.is_empty() || parts.len() > MAX_INTERPOLATION_PARTS {
                return Err(Error::InvalidProgram);
            }
            for &part in parts { slot(part)?; }
        },
        Instruction::Terminate { src } | Instruction::Return { src } | Instruction::Emit { src } => slot(*src)?,
        Instruction::VerifyParameter { slot: parameter, name, contract, variadic, by_ref } => {
            slot(*parameter)?;
            let frame = frame.ok_or(Error::InvalidProgram)?;
            if pc >= parameter_entries || *parameter >= frame.params
                || *by_ref != (frame.ref_mask & (1u32 << *parameter) != 0)
                || last_parameter.is_some_and(|last| last >= *parameter)
                || !classes::identifier(name.as_bytes()) || name.len() > limits.string_bytes
                || matches!(contract.kind,ParameterKind::Array|ParameterKind::Object|ParameterKind::Mixed|ParameterKind::True|ParameterKind::False)
                || (contract.kind == ParameterKind::Null && contract.nullable)
                || (*variadic && (*by_ref || *parameter + 1 != frame.params))
            {
                return Err(Error::InvalidProgram);
            }
            last_parameter = Some(*parameter);
        },
        Instruction::VerifyGeneralParameter { slot: parameter, name, contract, variadic } => {
            if !linked { return Err(Error::InvalidProgram); }
            slot(*parameter)?;
            let frame = frame.ok_or(Error::InvalidProgram)?;
            if pc >= parameter_entries || *parameter >= frame.params
                || frame.ref_mask & (1u32 << *parameter) != 0
                || last_parameter.is_some_and(|last| last >= *parameter)
                || !classes::identifier(name.as_bytes()) || name.len() > limits.string_bytes
                || (*variadic && *parameter + 1 != frame.params) {
                return Err(Error::InvalidProgram);
            }
            contract.metadata_cost(limits)?;
            last_parameter = Some(*parameter);
        },
        Instruction::VerifyReturn { src, dst } => {
            slot(*dst)?;
            if let Some(src) = src {
                slot(*src)?;
                if src == dst { return Err(Error::InvalidProgram); }
            }
        },
        Instruction::VarDump { args } => {
            if args.is_empty() || args.len() > MAX_ARGS { return Err(Error::ArgumentCount); }
            for arg in args { slot(*arg)?; }
        },
        Instruction::TryRegion { .. } => has_handlers = true,
        Instruction::FinallyRegion { .. } => { has_finally = true; has_handlers = true; },
        Instruction::Leave { target: to, .. } => { target(*to)?; has_handlers = true; },
        Instruction::FinallyEnd { .. } => has_handlers = true,
        Instruction::UnhandledMatch => {},
        Instruction::MatchFailure { subject } => slot(*subject)?,
        Instruction::ArrayNew { dst } => slot(*dst)?,
        Instruction::IntegerRange { dst, start, end, step } => {
            slot(*dst)?;
            slot(*start)?;
            slot(*end)?;
            if let Some(step) = step { slot(*step)?; }
        },
        Instruction::ArrayGet { dst, array, key } | Instruction::QuietArrayGet { dst, array, key } => { slot(*dst)?; slot(*array)?; slot(*key)?; },
        Instruction::DestructureGet { dst, array, key } => {
            slot(*dst)?; slot(*array)?; slot(*key)?;
            if dst == array || dst == key || array == key { return Err(Error::InvalidProgram); }
        },
        Instruction::DimensionAssign { root, property, parents, key, src, result } => {
            slot(*root)?; slot(*key)?; slot(*src)?;
            if let Some(r)=result {slot(*r)?; if r==root || r==key || r==src || parents.contains(r){return Err(Error::InvalidProgram);}}
            if parents.len() >= crate::array::MAX_ARRAY_DEPTH || property.as_ref().is_some_and(|name| name.len() > limits.string_bytes) { return Err(Error::ResourceLimit); }
            for p in parents { slot(*p)?; }
        },
        Instruction::ArraySet { array, key, src } => { slot(*array)?; slot(*src)?; if let Some(k)=key { slot(*k)?; } },
        Instruction::ArrayPathSet { array, parents, key, src } => {
            slot(*array)?; slot(*src)?;
            if parents.is_empty() || parents.len() >= crate::array::MAX_ARRAY_DEPTH { return Err(Error::ResourceLimit); }
            for p in parents { slot(*p)?; }
            if let Some(k)=key { slot(*k)?; }
        },
        Instruction::ArrayPathUnset { array, keys } => {
            slot(*array)?;
            if keys.len() < 2 || keys.len() > crate::array::MAX_ARRAY_DEPTH { return Err(Error::ResourceLimit); }
            for k in keys { slot(*k)?; }
        },
        Instruction::PropertyArraySet { object, name, parents, key, src } => {
            slot(*object)?; slot(*src)?;
            if name.len() > limits.string_bytes || parents.len() >= crate::array::MAX_ARRAY_DEPTH { return Err(Error::ResourceLimit); }
            for p in parents { slot(*p)?; }
            if let Some(k)=key { slot(*k)?; }
        },
        Instruction::PropertyArrayUnset { object, name, keys } => {
            slot(*object)?;
            if name.len() > limits.string_bytes || keys.is_empty() || keys.len() > crate::array::MAX_ARRAY_DEPTH { return Err(Error::ResourceLimit); }
            for k in keys { slot(*k)?; }
        },
        Instruction::ArrayCount { dst, array } => { slot(*dst)?; slot(*array)?; },
        Instruction::Clear { slot: s } => slot(*s)?,
        Instruction::LiveEdit{array,cursor,edit}=>{
            slot(*array)?;slot(*cursor)?;
            let check=|s:usize| if s==*array || s==*cursor{Err(Error::InvalidProgram)}else{slot(s)};
            match edit{
                LiveEdit::Set(key,src)=>{if let Some(k)=key{check(*k)?;}check(*src)?;},
                LiveEdit::Remove(k)|LiveEdit::Snapshot(k)=>check(*k)?
            }
            element_domain=true;
        },
        Instruction::ArrayUnset { array, key } => { slot(*array)?; slot(*key)?; },
        Instruction::ForeachRefStart{array,cursor}=>{
            slot(*array)?;slot(*cursor)?;if array==cursor{return Err(Error::InvalidProgram);}element_domain=true;
        },
        Instruction::ForeachRefNext{array,cursor,key,value,end}=>{
            slot(*array)?;slot(*cursor)?;slot(*value)?;target(*end)?;
            if array==cursor||array==value||cursor==value{return Err(Error::InvalidProgram);}
            if let Some(k)=key{slot(*k)?;if k==array||k==cursor||k==value{return Err(Error::InvalidProgram);}}
            element_domain=true;
        },
        Instruction::ForeachRefEnd{cursor}=>{slot(*cursor)?;element_domain=true;},
        Instruction::ForeachValueStart{array,snapshot,cursor}=>{
            slot(*array)?;slot(*snapshot)?;slot(*cursor)?;
            if array==snapshot||array==cursor||snapshot==cursor{return Err(Error::InvalidProgram);}
            element_domain=true;
        },
        Instruction::ForeachValueNext{snapshot,cursor,key,value,end}=>{
            slot(*snapshot)?;slot(*cursor)?;slot(*value)?;target(*end)?;
            if snapshot==cursor||snapshot==value||cursor==value{return Err(Error::InvalidProgram);}
            if let Some(k)=key{slot(*k)?;if k==snapshot||k==cursor||k==value{return Err(Error::InvalidProgram);}}
            element_domain=true;
        },
        Instruction::ForeachValueEnd{snapshot,cursor}=>{
            slot(*snapshot)?;slot(*cursor)?;if snapshot==cursor{return Err(Error::InvalidProgram);}element_domain=true;
        },
        Instruction::ForeachNext { snapshot, cursor, key, value, end } => {
            slot(*snapshot)?; slot(*cursor)?; slot(*value)?; target(*end)?;
            if snapshot == cursor || snapshot == value || cursor == value { return Err(Error::InvalidProgram); }
            if let Some(k)=key { slot(*k)?; if k==snapshot || k==cursor { return Err(Error::InvalidProgram); } }
        },
    }}
    if silence_depth!=0{return Err(Error::InvalidProgram)}
    if has_handlers { exceptions::validate(program, slots)?; }
    Ok((element_domain, has_handlers, has_finally))
}
