//! Request-local class metadata with linked public inheritance.
//! The module descriptor is borrowed immutably throughout execution; the heap
//! stores only a compact class tag alongside the existing object fields.
use super::{scalar, trace, Error, Function, Instruction as I, Limits, ThrowableClass, MAX_ARGS, MAX_FUNCTIONS};
use crate::{ByteString, Heap, ObjectId, Value};
use crate::lifecycle::Throwable;

pub const MAX_CLASSES: usize = 64;
pub const MAX_CLASS_PROPERTIES: usize = 64;
pub const MAX_CLASS_METHODS: usize = 32;
pub const MAX_CLASS_NAME: usize = 128;
pub const CLASS_METADATA_LIMIT: usize = 262_144;
pub const CLASS_WORK: usize = 64 * 1024 * 1024;
const ANALYSIS_WORK: usize = 64 * 1024 * 1024;
pub(crate) const CONSTRUCTOR_NAME: &[u8] = b"__construct";

#[derive(Debug)]
pub struct Method {
    pub name: ByteString,
    /// Index of the function body; slot zero is the immutable receiver.
    pub function: usize,
}
#[derive(Debug)]
pub struct Class {
    /// Canonical lowercase ASCII class name; properties retain their case.
    pub name: ByteString,
    pub properties: Vec<(ByteString, Value)>,
    pub methods: Vec<Method>,
}

pub(crate) fn identifier(name: &[u8]) -> bool {
    name.first().is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
        && name.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_')
}
pub(crate) fn qualified_identifier(name: &[u8]) -> bool {
    name.split(|&byte| byte == b'\\').all(identifier)
}
pub(crate) fn class_name(name: &[u8]) -> bool {
    if name.contains(&b'\\') {
        return qualified_identifier(name) && class_name(name.rsplit(|&b| b == b'\\').next().unwrap_or(name));
    }
    super::CatchTypes::for_class(name) == super::CatchTypes::default() && identifier(name) && ![b"stdclass".as_slice(),b"self",b"parent",b"static",b"int",b"float",b"string",b"bool",b"object",b"mixed",b"void",b"never",b"iterable",b"array",b"callable",b"true",b"false",b"null",b"resource",b"numeric",b"scalar",b"class",b"trait",b"interface",b"enum",b"namespace",b"use",b"function",b"public",b"private",b"protected",b"abstract",b"final",b"readonly",b"const",b"extends",b"implements",b"new",b"clone",b"instanceof",b"return",b"if",b"else",b"elseif",b"for",b"foreach",b"while",b"do",b"switch",b"case",b"default",b"match",b"throw",b"try",b"catch",b"finally",b"yield",b"fn",b"global",b"declare",b"goto",b"break",b"continue",b"echo",b"print",b"unset",b"isset",b"empty",b"list",b"include",b"include_once",b"require",b"require_once",b"eval",b"exit",b"die",b"and",b"or",b"xor",b"as",b"from",b"insteadof",b"endif",b"endfor",b"endforeach",b"endwhile",b"endswitch",b"enddeclare",b"__halt_compiler"].iter().any(|n|name.eq_ignore_ascii_case(n))
}
fn canonical(name: &[u8]) -> bool { identifier(name) && !name.iter().any(u8::is_ascii_uppercase) }
fn charge(left: &mut usize, n: usize) -> Result<(), Error> {
    *left = left.checked_sub(n).ok_or(Error::ResourceLimit)?;
    Ok(())
}
fn metadata_name(n: &ByteString, limits: Limits) -> Result<(), Error> {
    if n.len() > MAX_CLASS_NAME || n.len() > limits.string_bytes { return Err(Error::ResourceLimit); }
    if !identifier(n.as_bytes()) { return Err(Error::InvalidProgram); }
    Ok(())
}
fn literal_bytes(v: &Value, limits: Limits) -> Result<usize, Error> {
    if !scalar(v) || matches!(v,Value::Float(x) if !x.is_finite()) { return Err(Error::InvalidProgram); }
    match v { Value::Bytes(s) if s.len() > limits.string_bytes => Err(Error::ResourceLimit),
        Value::Bytes(s) => Ok(s.len()), _ => Ok(0) }
}
fn add(a: usize, b: usize) -> Result<usize, Error> { a.checked_add(b).ok_or(Error::ResourceLimit) }

/// Checked logical metadata accounting; byte payloads are counted even when
/// physically shared. No claim about allocator capacity or CPU cycles.
pub(crate) fn property_cost(name: &ByteString, v: &Value, limits: Limits) -> Result<usize, Error> {
    metadata_name(name, limits)?;
    if name.as_bytes()==b"this" {return Err(Error::InvalidProgram);}
    add(add(32,name.len())?,literal_bytes(v,limits)?)
}
pub(crate) fn linked_property_cost(name: &ByteString, value: &Value, limits: Limits, linked: bool) -> Result<usize, Error> {
    if !linked {
        return property_cost(name, value, limits);
    }
    match value {
        Value::Undefined => property_cost(name, &Value::Null, limits),
        Value::Array(_) => {
            let base = property_cost(name, &Value::Null, limits)?;
            let mut remaining = CLASS_METADATA_LIMIT.checked_sub(base).ok_or(Error::ResourceLimit)?;
            charge_literal_tree(value, limits, &mut remaining)?;
            Ok(CLASS_METADATA_LIMIT - remaining)
        }
        _ => property_cost(name, value, limits),
    }
}

// Recursive logical cost also bounds validation of repeated shared children.
fn charge_literal_tree(value: &Value, limits: Limits, remaining: &mut usize) -> Result<(), Error> {
    let Value::Array(array) = value else {
        return charge(remaining, literal_bytes(value, limits)?);
    };
    if array.has_identity_edges() || array.len() > super::ARRAY_ENTRIES {
        return Err(Error::InvalidProgram);
    }
    charge(remaining, 32)?;
    for index in 0..array.len() {
        let (key, value) = array.entry(index).ok_or(Error::InvalidProgram)?;
        let key_bytes = key.as_bytes().map_or(0, <[u8]>::len);
        if key_bytes > limits.string_bytes {
            return Err(Error::ResourceLimit);
        }
        charge(remaining, add(32, key_bytes)?)?;
        charge_literal_tree(value, limits, remaining)?;
    }
    Ok(())
}
pub(crate) fn class_name_cost(name: &ByteString, limits: Limits) -> Result<usize, Error> {
    if name.len() > MAX_CLASS_NAME || name.len() > limits.string_bytes { return Err(Error::ResourceLimit); }
    if !qualified_identifier(name.as_bytes()) { return Err(Error::InvalidProgram); }
    add(32, name.len())
}
pub(crate) fn name_cost(name: &ByteString, limits: Limits) -> Result<usize, Error> {
    metadata_name(name, limits)?;
    add(32,name.len())
}

pub(super) fn tag(index: usize) -> Result<u16, Error> {
    if index>=MAX_CLASSES {return Err(Error::InvalidProgram);}
    u16::try_from(index+1).map_err(|_|Error::InvalidProgram)
}

pub(super) fn display_name(
    tag: u16, classes: &[Class], source: Option<trace::Source<'_>>, limit: usize,
    builtin_names: &mut [Option<ByteString>; 1 + ThrowableClass::BUILTINS.len()],
) -> Result<ByteString, Error> {
    let builtin = if tag == 0 {
        Some((0, b"stdClass".as_slice()))
    } else {
        ThrowableClass::from_tag(tag)
            .map(|class| (1 + usize::from(u16::MAX - tag), class.name().as_bytes()))
    };
    if let Some((index, value)) = builtin {
        let cached = &mut builtin_names[index];
        if let Some(name) = cached.as_ref() { return Ok(name.share()); }
        let name = ByteString::from_bytes(value, limit)?;
        *cached = Some(name.share());
        return Ok(name);
    }
    let index = usize::from(tag - 1);
    let declared = classes.get(index).ok_or(Error::InvalidProgram)?;
    let name = source.and_then(|source| source.layout.classes.get(index)).unwrap_or(&declared.name);
    if let Some(source)=source {
        if let Some((serial,(_,line)))=source.layout.anonymous.iter().enumerate().find(|(_,pair)|pair.0==index){
            let mut number=[0u8;20];
            return Ok(ByteString::from_slices(&[name.as_bytes(),b"\0",source.file,b":",super::integer_bytes(i64::from(*line),&mut number),b"$",&[b'0'+serial as u8]],limit,limit)?)
        }
    }
    if name.limit() == limit { Ok(name.share()) } else { Ok(ByteString::from_bytes(name.as_bytes(), limit)?) }
}

#[derive(Clone, Copy)]
pub(crate) enum ThrowableMethod { Severity, Message, Code, Previous, File, Line, TraceString, ToString }

impl ThrowableMethod {
    pub(crate) fn named(name: &[u8]) -> Option<Self> {
        if name.eq_ignore_ascii_case(b"getSeverity") { Some(Self::Severity) }
        else if name.eq_ignore_ascii_case(b"getMessage") { Some(Self::Message) }
        else if name.eq_ignore_ascii_case(b"getCode") { Some(Self::Code) }
        else if name.eq_ignore_ascii_case(b"getPrevious") { Some(Self::Previous) }
        else if name.eq_ignore_ascii_case(b"getFile") { Some(Self::File) }
        else if name.eq_ignore_ascii_case(b"getLine") { Some(Self::Line) }
        else if name.eq_ignore_ascii_case(b"getTraceAsString") { Some(Self::TraceString) }
        else if name.eq_ignore_ascii_case(b"__toString") { Some(Self::ToString) }
        else { None }
    }
}

pub(super) fn validate_method_name(name: &ByteString, classes: &[Class], limits: Limits) -> Result<(), Error> {
    metadata_name(name, limits)?;
    if (classes.is_empty() && ThrowableMethod::named(name.as_bytes()).is_none()) || !canonical(name.as_bytes()) || (name.as_bytes().starts_with(b"__") && ![b"__tostring".as_slice(), b"__invoke".as_slice(),b"__call",b"__get",b"__set",b"__isset",b"__unset",b"__clone",b"__serialize",b"__unserialize",b"__sleep",b"__wakeup"].contains(&name.as_bytes())) {
        return Err(Error::InvalidProgram);
    }
    Ok(())
}

pub(super) enum MethodTarget<'heap> {
    User(usize),
    Throwable(ThrowableMethod, &'heap Throwable),
}

fn lookup_work(count: usize, linked: bool) -> Result<usize, Error> {
    let comparisons = if linked && count != 0 {
        (usize::BITS - count.leading_zeros()) as usize + 1
    } else { count };
    add(32, comparisons.checked_mul(1 + MAX_CLASS_NAME).ok_or(Error::ResourceLimit)?)
}

pub(super) fn find_method<'a>(class: &'a Class, name: &[u8], linked: bool) -> Option<&'a Method> {
    if linked {
        class.methods.binary_search_by(|method| {
            method.name.as_bytes().iter().copied().cmp(name.iter().map(u8::to_ascii_lowercase))
        }).ok().map(|index| &class.methods[index])
    } else {
        class.methods.iter().find(|method| method.name.as_bytes() == name)
    }
}

/// A private instance method belongs to the lexical declaration, not to the
/// virtual slot of a same-named method introduced by a descendant. The receiver
/// must still be an instance of the declaring class. No receiver is fabricated.
pub(super) fn lexical_private_method(
    source: Option<trace::Source<'_>>, classes: &[Class], receiver: usize,
    scope: Option<usize>, name: &[u8], ancestors: &[u64], mut charge: impl FnMut(usize)->Result<(),Error>,
) -> Result<Option<usize>, Error> {
    let Some(source) = source else { return Ok(None); };
    if source.layout.authority.method_visibility.is_empty() { return Ok(None); }
    let Some(scope) = scope else { return Ok(None); };
    let declared = classes.get(scope).ok_or(Error::InvalidProgram)?;
    if ancestors.get(receiver).ok_or(Error::InvalidProgram)? & (1u64 << scope) == 0 { return Ok(None); }
    charge(lookup_work(declared.methods.len(), true)?)?;
    let Some(method) = find_method(declared, name, true) else { return Ok(None); };
    let body = source.layout.bodies.get(method.function).ok_or(Error::InvalidProgram)?;
    let visibility = source.layout.authority.method_visibility.get(method.function).ok_or(Error::InvalidProgram)?;
    Ok((body.class==Some(scope) && !body.is_static && *visibility==super::class_authority::Visibility::Private).then_some(method.function))
}

/// Resolve against the receiver's own immutable class descriptor. Bound the
/// full scan before examining any method name.
pub(super) fn resolve_method<'heap>(
    heap: &'heap Heap, id: ObjectId, name: &ByteString, classes: &[Class],
    source: Option<trace::Source<'_>>, scope: Option<usize>, ancestors: &[u64],
) -> Result<MethodTarget<'heap>, Error> {
    if let Some(method) = ThrowableMethod::named(name.as_bytes()) {
        if let Some(data) = heap.throwable(id)? {
            heap.charge_class_work(32)?;
            return Ok(MethodTarget::Throwable(method, data));
        }
    }
    let receiver = usize::from(heap.object_class(id)?).checked_sub(1).ok_or(Error::UnsupportedOperands)?;
    let class = classes.get(receiver).ok_or(Error::UnsupportedOperands)?;
    if let Some(function) = lexical_private_method(source, classes, receiver, scope, name.as_bytes(), ancestors,
        |work| { heap.charge_class_work(work)?; Ok(()) })? {
        return Ok(MethodTarget::User(function));
    }
    let linked = source.is_some();
    heap.charge_class_work(lookup_work(class.methods.len(), linked)?)?;
    let found = find_method(class, name.as_bytes(), linked);
    found.map(|method| MethodTarget::User(method.function)).ok_or(Error::UnsupportedOperands)
}

pub(super) fn debug_hook(heap: &Heap, id: ObjectId, classes: &[Class]) -> Result<Option<usize>, Error> {
    let tag = usize::from(heap.object_class(id)?);
    let Some(index) = tag.checked_sub(1) else { return Ok(None) };
    let class = classes.get(index).ok_or(Error::InvalidProgram)?;
    heap.charge_class_work(lookup_work(class.methods.len(), true)?)?;
    Ok(find_method(class, b"__debuginfo", true).map(|m|m.function))
}

pub(super) fn property_hook(heap: &Heap, id: ObjectId, classes: &[Class], name: &[u8]) -> Result<Option<usize>, Error> {
    let tag = usize::from(heap.object_class(id)?);
    let Some(index) = tag.checked_sub(1) else { return Ok(None) };
    let Some(class) = classes.get(index) else { return Ok(None); };
    heap.charge_class_work(lookup_work(class.methods.len(), true)?)?;
    Ok(find_method(class, name, true).map(|m|m.function))
}

pub(super) fn constructor_function(heap: &Heap, owner: usize, classes: &[Class]) -> Result<usize, Error> {
    let class = classes.get(owner).ok_or(Error::InvalidProgram)?;
    heap.charge_class_work(lookup_work(class.methods.len(), true)?)?;
    find_method(class, CONSTRUCTOR_NAME, true).map(|method|method.function).ok_or(Error::InvalidProgram)
}

/// A single bounded validation before any object is instantiated. All bodies
/// and metadata entries are checked, including uncalled methods and dead IR.
/// Ordinary modules avoid this extra pass entirely.
pub(crate) fn validate_classes(
    main: &[I], functions: &[Function], classes: &[Class], parents: &[Option<usize>], limits: Limits, linked: bool,
) -> Result<(), Error> {
    if classes.len()>MAX_CLASSES || functions.len()>MAX_FUNCTIONS {return Err(Error::ResourceLimit);}
    if !parents.is_empty() && parents.len() != classes.len() { return Err(Error::InvalidProgram); }
    let mut owner=[None;MAX_FUNCTIONS];
    let mut metadata=CLASS_METADATA_LIMIT;
    let mut work=ANALYSIS_WORK;
    for (index,c) in classes.iter().enumerate(){
        let parent = parents.get(index).copied().flatten();
        if parent.is_some_and(|parent| parent >= index) { return Err(Error::InvalidProgram); }
        charge(&mut metadata,class_name_cost(&c.name,limits)?)?;
        if c.name.as_bytes().iter().any(u8::is_ascii_uppercase) || !class_name(c.name.as_bytes()){return Err(Error::InvalidProgram);}
        if c.properties.len()>MAX_CLASS_PROPERTIES || c.methods.len()>MAX_CLASS_METHODS{return Err(Error::ResourceLimit);}
        for earlier in &classes[..index] {
            charge(&mut work,add(1,c.name.len().max(earlier.name.len()))?)?;
            if earlier.name.as_bytes()==c.name.as_bytes(){return Err(Error::InvalidProgram);}
        }
        for (i,(name,value)) in c.properties.iter().enumerate(){
            charge(&mut metadata,linked_property_cost(name,value,limits,linked)?)?;
            for (prior,_) in &c.properties[..i] {
                charge(&mut work,add(1,name.len().max(prior.len()))?)?;
                // Linked declarations are checked by class_authority::validate,
                // which can distinguish private slots from duplicate declarations.
                if !linked && prior.as_bytes()==name.as_bytes(){return Err(Error::InvalidProgram);}
            }
        }
        for (i,m) in c.methods.iter().enumerate(){
            charge(&mut metadata,name_cost(&m.name,limits)?)?;
            let name = m.name.as_bytes();
            if !canonical(name) || (name.starts_with(b"__") && name != CONSTRUCTOR_NAME && name != b"__invoke" && !(linked && [b"__call".as_slice(),b"__get",b"__set",b"__isset",b"__unset",b"__tostring",b"__debuginfo",b"__destruct",b"__clone",b"__serialize",b"__unserialize",b"__sleep",b"__wakeup"].contains(&name))) {
                return Err(Error::InvalidProgram);
            }
            let f=functions.get(m.function).ok_or(Error::InvalidFunction)?;
            if f.params == 0 || f.params > MAX_ARGS || f.params > f.slots
                || f.ref_mask & 1 != 0 || (f.ref_mask != 0 && name != CONSTRUCTOR_NAME)
            {
                return Err(Error::InvalidProgram);
            }
            let entry=owner.get_mut(m.function).ok_or(Error::InvalidFunction)?;
            if entry.is_some() {
                let parent = parent.ok_or(Error::InvalidProgram)?;
                if !classes[parent].methods.iter().any(|method| {
                    method.function == m.function && method.name.as_bytes() == name
                }) {
                    return Err(Error::InvalidProgram);
                }
            } else {
                *entry = Some(index);
            }
            for prior in &c.methods[..i] {
                charge(&mut work,add(1,m.name.len().max(prior.name.len()))?)?;
                if prior.name.as_bytes()==m.name.as_bytes(){return Err(Error::InvalidProgram);}
            }
        }
    }
    for (code,method) in std::iter::once((main,None)).chain(functions.iter().enumerate().map(|(id,f)|(f.code.as_slice(),owner[id]))) {
        for i in code {
            charge(&mut work,1)?;
            match i {
                I::ClassNew{class,..}|I::MethodReceiver{class,..}=>{classes.get(*class).ok_or(Error::InvalidProgram)?;},
                I::MethodCall{class,function,..}=>{
                    let class = classes.get(*class).ok_or(Error::InvalidProgram)?;
                    if !class.methods.iter().any(|method| method.function == *function) {
                        return Err(Error::InvalidFunction);
                    }
                },
                I::Call{function,..}=>{if owner.get(*function).ok_or(Error::InvalidFunction)?.is_some(){return Err(Error::InvalidFunction);}},
                I::StaticMethodAccess{function}=>{
                    if !linked || owner.get(*function).ok_or(Error::InvalidFunction)?.is_some() { return Err(Error::InvalidFunction); }
                },
                I::CreateClosure{function,..}=>{
                    // A captured receiver is data, not permission to enter a method body.
                    if !linked || owner.get(*function).ok_or(Error::InvalidFunction)?.is_some() { return Err(Error::InvalidFunction); }
                },
                _=>{},
            }
            if let Some(c)=method {
                // Source array literals allocate a fresh table. Reading a
                // receiver as an element does not bind or overwrite slot zero.
                match i {
                    I::ArrayNew{dst} if linked && *dst!=0 => {},
                    I::ArraySet{array,key,..} if linked && *array!=0 && *key!=Some(0) => {},
                    I::DimensionAssign{root:0,property:Some(name),parents,key,src,result} if linked && !parents.contains(&0) && *key!=0 && *src!=0 && *result!=Some(0) && classes[c].properties.iter().any(|(n,_)|n.as_bytes()==name.as_bytes()) => {},
                    I::DimensionAssign{root,property:None,parents,key,src,result} if linked && *root!=0 && parents.is_empty() && *key!=0 && *src!=0 && *result!=Some(0) => {},
                    I::ObjectNew{dst}|I::ClassNew{dst,..} if linked && *dst!=0 => {},
                    I::Copy{dst,src:0} if linked && *dst!=0 => {},
                    I::Return{src:0} if linked => {},
                    I::VerifyReturn{src:Some(0),dst} if linked && *dst!=0 => {},
                    I::PropertySet{object:0,name,src:0} if linked && classes[c].properties.iter().any(|(n,_)|n.as_bytes()==name.as_bytes())=>{},
                    _ => validate_method_instruction(i,&classes[c],functions,&mut work,linked)?,
                }
            }
        }
    }
    Ok(())
}

// Closed method domain: scalar locals and, for linked bodies, tables and object
// identities. Slot zero is the immutable receiver. It may be captured by
// value into a separate heap environment; it cannot become an alias or a
// destination. Other method-local alias domains remain
// restricted; a constructor parameter may bind its existing scalar cell.
fn validate_method_instruction(i:&I,class:&Class,functions:&[Function],work:&mut usize,linked:bool)->Result<(),Error>{
    let property=|name:&ByteString,work:&mut usize|->Result<(),Error>{
        for (k,_) in &class.properties {
            charge(work,add(1,k.len().max(name.len()))?)?;
            if k.as_bytes()==name.as_bytes(){return Ok(());}
        }
        Err(Error::InvalidProgram)
    };
    match i {
        I::FinallyRegion { protected_cleanup, handler_cleanup, .. }
            if !protected_cleanup.contains(&0) && !handler_cleanup.contains(&0) => Ok(()),
        I::Leave { cleanup, .. } if !cleanup.contains(&0) => Ok(()),
        I::FinallyEnd { .. } => Ok(()),
        I::TryRegion { catches, cleanup, .. }
            if catches.iter().all(|clause| clause.binding.is_none() || linked && clause.binding!=Some(0)) && !cleanup.contains(&0) => Ok(()),
        I::Relation{dst,..} if linked && *dst!=0=>Ok(()),
        I::CalledClass{dst}|I::LexicalClass{dst,..} if linked && *dst!=0=>Ok(()),
        I::ObjectVars{dst,..}|I::PrintTrace{dst,..} if linked && *dst!=0=>Ok(()),
        I::ParentClass{dst,src,..} if linked && *dst!=0 && *src!=Some(0)=>Ok(()),
        I::DiagnosticPrepare{base,src,level:None,event:super::DiagnosticEvent::BuiltinDeprecation}
            if linked && *base!=0 && *src!=0=>Ok(()),
        I::DiagnosticFinish{base} if linked && *base!=0=>Ok(()),
        I::HandlerCall{dst,callable,args} if linked && *callable>1
            && callable.checked_add(6)==Some(*dst)
            && args.iter().copied().eq(callable+2..*dst)=>Ok(()),
        I::FrameArgs{dst,index,..} if linked && *dst!=0 && *index!=Some(0)=>Ok(()),
        I::Deprecation{..} if linked=>Ok(()),
        I::CloneObject{dst,..}|I::CloneCall{dst,..} if linked && *dst!=0=>Ok(()),
        // Read identity without moving the receiver. Enum match arms use
        // the same strict comparison and fallthrough as ordinary objects.
        I::Binary{dst,op:super::Op::StrictEq | super::Op::StrictNe,..} if linked && *dst != 0 => Ok(()),
        I::MatchFailure{subject:0} if linked => Ok(()),
        I::QuietPropertyGet{dst,..} if linked && *dst!=0 => Ok(()),
        I::ArrayUnset{array,key} if linked && *array!=0 && *key!=0 => Ok(()),
        I::ArrayPathUnset{array,keys} if linked && *array!=0 && !keys.contains(&0) => Ok(()),
        I::PropertyArrayUnset{object:0,name,keys} if linked && !keys.contains(&0) => property(name,work),
        I::PropertyArraySet{object,name,parents,key,..} if linked && *key!=Some(0) && !parents.contains(&0) => {
            if *object==0 { property(name,work) } else { Ok(()) }
        },
        I::PropertyUpdateGuard{value,name,..} if *value!=0 && linked=>property(name,work),
        I::ComputedRead{dst,..} if linked && *dst!=0=>Ok(()),
        I::PropertyGet{dst,object,name}|I::QuietPropertyGet{dst,object,name,..} if (*object==0||linked)&&*dst!=0=>property(name,work),
        I::PropertySet{object,name,src} if (*object==0||linked)&&*src!=0=>property(name,work),
        // Scoped calls borrow the immutable receiver in slot zero. No
        // object-bearing temporary is introduced in a scalar method frame.
        I::MethodNamedReceiver {dst:0,src:0,..} if linked => Ok(()),
        I::MethodNamedReceiver {dst,..} if linked && *dst!=0 => Ok(()),
        I::MethodCall {dst,args,..} if linked && *dst!=0 && !args.is_empty() && !args[1..].contains(&0) => Ok(()),
        I::StaticConstructorFault {..} if linked => Ok(()),
        I::TrackDestructor {src} if linked && *src != 0 => Ok(()),
        I::ForeachNext{snapshot,cursor,key,value,..} if linked && *snapshot!=0 && *cursor!=0 && *key!=Some(0) && *value!=0=>Ok(()),
        I::MethodNamedCall {dst,args,..} if linked && *dst!=0 && !args.is_empty() && !args[1..].contains(&0) => Ok(()),
        I::PropertyUnset {object:0,..} if linked => Ok(()),
        I::CreateClosure { dst, function, captures } if linked && *dst != 0 => {
            let body = functions.get(*function).ok_or(Error::InvalidFunction)?;
            if body.ref_mask != 0 || captures.len() > MAX_ARGS { return Err(Error::InvalidProgram); }
            charge(work, captures.len())?;
            // Method frames have not opened local reference capture. The
            // receiver is copied as an identity, never promoted to a cell.
            let mut receiver = false;
            for (index, &(from, target, by_ref)) in captures.iter().enumerate() {
                if by_ref || target < body.params || target >= body.slots
                    || captures[..index].iter().any(|&(_, previous, _)| previous == target)
                    || (from == 0 && receiver)
                { return Err(Error::InvalidProgram); }
                receiver |= from == 0;
                charge(work, index)?;
            }
            Ok(())
        },
        // Binding may change a local CV, never the immutable receiver.
        I::BindGlobal { dst, .. } if linked && *dst != 0 => Ok(()),
        I::VarDump {args} if linked && args.as_slice()==[0] => Ok(()),
        I::ExceptionHandler{dst,src} if linked && *dst!=0 && *src!=Some(0)=>Ok(()),
        I::ShutdownRegister{args} if linked && !args.contains(&0)=>Ok(()),
        I::BindClosure{..}|I::MissingMethod{..} if linked=>Ok(()),
        I::StaticMethodAccess { .. } if linked => Ok(()),
        I::ReadGlobalConstant { .. } | I::DefineGlobalConstant { .. } | I::LookupGlobalConstant { .. } if linked => {
            let mut receiver = false;
            crate::compiler::visit_instruction_slots(i, |slot| { receiver |= slot == 0; });
            if receiver { Err(Error::InvalidProgram) } else { Ok(()) }
        },
        I::ErrorExceptionNew{dst,args} if linked && *dst!=0 && args.iter().flatten().all(|&s|s!=0)=>Ok(()),
        I::ThrowableNew{dst,args,..} if linked && *dst!=0 && args.iter().flatten().all(|&s|s!=0)=>Ok(()),
        I::Throw{src} if linked&&*src!=0=>Ok(()),
        I::ArrayGet{dst,array,key}|I::QuietArrayGet{dst,array,key} if linked && *dst!=0 && *array!=0 && *key!=0=>Ok(()),
        I::ArrayCount{dst,array} if linked && *dst!=0 && *array!=0=>Ok(()),
        // Read-only and cursor builtins operate on verified non-receiver slots. The
        // general verifier already checks arity and the runtime charges work.
        I::Sequence{dst,op,args} if linked && (!op.mutates() || op.moves_cursor()) && *dst!=0 && !args.contains(&0)=>Ok(()),
        I::IntegerRange{dst,start,end,step} if linked && *dst!=0 && *start!=0 && *end!=0 && *step!=Some(0)=>Ok(()),
        I::VerifyParameter { by_ref: true, .. } => Err(Error::InvalidProgram),
        I::Const{..}|I::Copy{..}|I::MoveTemporary{..}|I::Binary{..}|I::IntDiv{..}|I::Unary{..}|I::Cast{..}|I::Truth{..}|I::Presence{..}|I::NullsafeCheck{..}|I::Silence{..}|I::ErrorReporting{..}|I::StringLength{..}|I::StringRepeat{..}|I::Bin2Hex{..}|I::StringCompare{..}|I::GetClass{..}|I::TypeInspect{..}|I::InstanceOf{..}|I::Interpolate{..}|I::Jump{..}|I::JumpIfFalse{..}|I::VerifyParameter{..}|I::VerifyGeneralParameter{..}|I::VerifyReturn{..}|I::Terminate{..}|I::Return{..}|I::Emit{..}|I::VarDump{..}|I::PrintR{..}|I::Clear{..}|I::UnhandledMatch|I::MatchFailure{..}|I::Call{..}|I::DynamicCall{..}|I::DynamicArrayCall{..}=>{
            if let I::Call{function,..}=i {
                if functions.get(*function).ok_or(Error::InvalidFunction)?.ref_mask!=0{return Err(Error::InvalidProgram);}
            }
            let mut receiver=false;
            crate::compiler::visit_instruction_slots(i,|s|{receiver|=s==0;});
            if receiver{Err(Error::InvalidProgram)}else{Ok(())}
        },
        _=>Err(Error::InvalidProgram),
    }
}

/// Logical instance cost before reservation (one field vector, shared scalar
/// defaults, no reference-cell creation). Payload bytes counted conservatively.
pub(super) fn instance_cost(c:&Class,limits:Limits,linked:bool)->Result<usize,Error>{
    c.properties.iter().try_fold(32usize,|n,(k,v)|add(n,linked_property_cost(k,v,limits,linked)?))
}

#[cfg(test)]
mod closure_domain_tests {
    use super::*;

    fn closure_body() -> Function {
        Function { code: vec![I::Return { src: 0 }], slots: 3, params: 1, ref_mask: 0 }
    }

    fn class() -> Class {
        Class { name: ByteString::from_bytes(b"c", 64).unwrap(), properties: Vec::new(), methods: Vec::new() }
    }

    #[test]
    fn method_closure_requires_linkage_and_immutable_receiver() {
        let functions = [closure_body()];
        let class = class();
        let check = |dst, captures, linked| {
            let mut work = ANALYSIS_WORK;
            validate_method_instruction(&I::CreateClosure { dst, function: 0, captures },
                &class, &functions, &mut work, linked)
        };
        assert_eq!(check(2, vec![(0, 1, false)], true), Ok(()));
        assert_eq!(check(2, vec![], true), Ok(()));
        assert_eq!(check(0, vec![(0, 1, false)], true), Err(Error::InvalidProgram));
        assert_eq!(check(2, vec![(0, 1, true)], true), Err(Error::InvalidProgram));
        assert_eq!(check(2, vec![(1, 1, true)], true), Err(Error::InvalidProgram));
        assert_eq!(check(2, vec![(0, 0, false)], true), Err(Error::InvalidProgram));
        assert_eq!(check(2, vec![(0, 3, false)], true), Err(Error::InvalidProgram));
        assert_eq!(check(2, vec![(0, 1, false), (1, 1, false)], true), Err(Error::InvalidProgram));
        assert_eq!(check(2, vec![(0, 1, false), (0, 2, false)], true), Err(Error::InvalidProgram));
        assert_eq!(check(2, vec![(0, 1, false)], false), Err(Error::InvalidProgram));
    }

    #[test]
    fn closure_cannot_target_an_instance_method_even_in_linked_ir() {
        let mut class = class();
        class.methods.push(Method { name: ByteString::from_bytes(b"m", 64).unwrap(), function: 0 });
        let functions = [closure_body()];
        let main = [I::CreateClosure { dst: 1, function: 0, captures: Vec::new() }];
        assert_eq!(validate_classes(&main, &functions, &[class], &[], crate::compiler::DEFAULT_LIMITS, true), Err(Error::InvalidFunction));
    }
}
