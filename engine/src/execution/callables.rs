//! Source-bound first-class callback resolution. No Zend interoperability or unsafe handles.
//! A target is an immutable function index and an optional existing receiver identity.
use super::{classes, trace, Class, Error, Limits, MAX_CLASS_NAME};
use crate::{ArrayKey, ByteString, Heap, ObjectId, Value};

#[derive(Clone, Copy)]
pub(super) struct Target {
    pub function: usize,
    pub receiver: Option<ObjectId>,
    pub method: bool,
    pub closure: Option<ObjectId>,
}

fn class_method(
    owner: &[u8],
    member: &[u8],
    heap: &Heap,
    classes: &[Class],
    source: trace::Source<'_>,
    ancestors: &[u64],
) -> Result<Target, Error> {
    let owner = owner.strip_prefix(b"\\").unwrap_or(owner);
    if owner.len() > MAX_CLASS_NAME || member.len() > MAX_CLASS_NAME {
        return Err(Error::ResourceLimit);
    }
    let class_index = classes
        .iter()
        .position(|class| class.name.as_bytes().eq_ignore_ascii_case(owner))
        .ok_or(Error::UnsupportedOperands)?;
    let ancestry = *ancestors.get(class_index).ok_or(Error::InvalidProgram)?;
    // Static methods are source-linked bodies, not instance method table entries.
    // Validate the entire bounded lookup cost before selecting the effective
    // declaration. Descendants override ancestors, including their access mode.
    heap.charge_class_work(
        source
            .layout
            .bodies
            .len()
            .checked_mul(1 + MAX_CLASS_NAME)
            .ok_or(Error::ResourceLimit)?,
    )?;
    let mut selected: Option<(usize, usize)> = None;
    for (function, body) in source.layout.bodies.iter().enumerate() {
        let Some(declaring_class) = body.class else {
            continue;
        };
        if declaring_class >= classes.len() {
            return Err(Error::InvalidProgram);
        }
        if ancestry & (1u64 << declaring_class) == 0
            || !body.name.as_bytes().eq_ignore_ascii_case(member)
        {
            continue;
        }
        if selected.is_none_or(|(_, owner)| declaring_class > owner) {
            selected = Some((function, declaring_class));
        }
    }
    let (function, _) = selected.ok_or(Error::UnsupportedOperands)?;
    let body = source
        .layout
        .bodies
        .get(function)
        .ok_or(Error::InvalidProgram)?;
    if !body.is_static {
        return Err(Error::UnsupportedOperands);
    }
    // Visibility is checked by the shared method-authority gate before a frame
    // is entered. An inaccessible override never falls back to its ancestor.
    Ok(Target {
        function,
        receiver: None,
        method: true,
        closure: None,
    })
}

fn object_method(
    receiver: ObjectId,
    member: &[u8],
    heap: &Heap,
    classes: &[Class],
    source: trace::Source<'_>,
    scope: Option<usize>,
    ancestors: &[u64],
    limits: Limits,
) -> Result<Target, Error> {
    if member.len() > MAX_CLASS_NAME {
        return Err(Error::ResourceLimit);
    }
    let name = ByteString::from_bytes(member, limits.string_bytes)?;
    let target = classes::resolve_method(
        heap,
        receiver,
        &name,
        classes,
        Some(source),
        scope,
        ancestors,
    )?;
    let classes::MethodTarget::User(function) = target else {
        return Err(Error::UnsupportedOperands);
    };
    let body = source
        .layout
        .bodies
        .get(function)
        .ok_or(Error::InvalidProgram)?;
    if body.is_static {
        return Err(Error::UnsupportedOperands);
    }
    Ok(Target {
        function,
        receiver: Some(receiver),
        method: true,
        closure: None,
    })
}

pub(super) fn resolve(
    callback: &Value,
    heap: &Heap,
    classes: &[Class],
    source: trace::Source<'_>,
    scope: Option<usize>,
    ancestors: &[u64],
    limits: Limits,
) -> Result<Target, Error> {
    match callback {
        Value::Bytes(bytes) => {
            let name = bytes
                .as_bytes()
                .strip_prefix(b"\\")
                .unwrap_or(bytes.as_bytes());
            if let Some(split) = name.windows(2).position(|bytes| bytes == b"::") {
                return class_method(
                    &name[..split],
                    &name[split + 2..],
                    heap,
                    classes,
                    source,
                    ancestors,
                );
            }
            let work = source
                .layout
                .bodies
                .len()
                .checked_mul(1usize.checked_add(name.len()).ok_or(Error::ResourceLimit)?)
                .ok_or(Error::ResourceLimit)?;
            heap.charge_class_work(work)?;
            let function = source
                .layout
                .bodies
                .iter()
                .position(|body| {
                    body.class.is_none()
                        && body.name.as_bytes() != b"{closure}"
                        && body.name.as_bytes().eq_ignore_ascii_case(name)
                })
                .ok_or(Error::UnsupportedOperands)?;
            Ok(Target {
                function,
                receiver: None,
                method: false,
                closure: None,
            })
        }
        Value::Object(id) => match heap.closure_function(*id)? {
            Some(function) => Ok(Target {
                function,
                receiver: None,
                method: false,
                closure: Some(*id),
            }),
            None => object_method(
                *id,
                b"__invoke",
                heap,
                classes,
                source,
                scope,
                ancestors,
                limits,
            ),
        },
        Value::Array(array) => {
            if array.len() != 2 {
                return Err(Error::UnsupportedOperands);
            }
            let owner = array
                .get(&ArrayKey::int(0))
                .ok_or(Error::UnsupportedOperands)?;
            let method = array
                .get(&ArrayKey::int(1))
                .ok_or(Error::UnsupportedOperands)?;
            let Value::Bytes(method) = method else {
                return Err(Error::UnsupportedOperands);
            };
            match owner {
                Value::Object(id) if method.as_bytes().eq_ignore_ascii_case(b"__invoke") && heap.closure_function(*id)?.is_some()=>Ok(Target{
                    function:heap.closure_function(*id)?.ok_or(Error::InvalidProgram)?, receiver:None,method:false,closure:Some(*id)
                }),
                Value::Object(id) => match object_method(*id,method.as_bytes(),heap,classes,source,scope,ancestors,limits) {
                    Err(Error::UnsupportedOperands)=>{
                        let owner=trace::object_name(heap,*id,Some(source.layout),classes)?;
                        class_method(owner,method.as_bytes(),heap,classes,source,ancestors)
                    }
                    resolved=>resolved
                },
                Value::Bytes(class) => class_method(
                    class.as_bytes(),
                    method.as_bytes(),
                    heap,
                    classes,
                    source,
                    ancestors,
                ),
                _ => Err(Error::UnsupportedOperands),
            }
        }
        _ => Err(Error::UnsupportedOperands),
    }
}

fn invalid_direct_method(
    class: &[u8],
    member: &[u8],
    heap: &Heap,
    classes: &[Class],
    source: trace::Source<'_>,
    class_scope: (Option<usize>, &[u64]),
    limit: usize,
) -> Result<ByteString, Error> {
    let make = |parts: &[&[u8]]| ByteString::from_slices(parts, limit, limit).map_err(Error::from);
    let class = class.strip_prefix(b"\\").unwrap_or(class);
    let (receiver, ancestors) = class_scope;
    heap.charge_class_work((classes.len() + 2 * source.layout.bodies.len()) * (MAX_CLASS_NAME + 1))?;
    let Some(owner) = source.layout.classes.iter().position(|known| known.as_bytes().eq_ignore_ascii_case(class)) else {
        if class.eq_ignore_ascii_case(b"stdClass") {
            return make(&[b"Call to undefined method stdClass::", member, b"()"]);
        }
        return make(&[b"Class \"", class, b"\" not found"]);
    };
    let ancestry = *ancestors.get(owner).ok_or(Error::InvalidProgram)?;
    let selected = source.layout.bodies.iter()
        .filter_map(|body| body.class.map(|class| (class, body)))
        .filter(|(class, body)| {
            ancestry & (1u64 << class) != 0 && body.name.as_bytes().eq_ignore_ascii_case(member)
        })
        .max_by_key(|(class, _)| *class);
    if let Some((defining_class, body)) = selected {
        if !body.is_static {
            let name = source.layout.classes.get(defining_class).ok_or(Error::InvalidProgram)?;
            return make(&[b"Non-static method ", name.as_bytes(), b"::", body.name.as_bytes(),
                          b"() cannot be called statically"]);
        }
        return Err(Error::UnsupportedOperands);
    }
    let name = source.layout.classes[owner].as_bytes();
    let instance_magic = receiver.is_some_and(|class| {
        ancestors.get(class).is_some_and(|map| map & (1u64 << owner) != 0)
    }) && source.layout.bodies.iter().any(|body| {
        body.class.is_some_and(|class| ancestry & (1u64 << class) != 0)
            && !body.is_static && body.name.as_bytes().eq_ignore_ascii_case(b"__call")
    });
    if instance_magic {
        return make(&[b"Non-static method ", name, b"::", member, b"() cannot be called statically"]);
    }
    make(&[b"Call to undefined method ", name, b"::", member, b"()"])
}

/// Dynamic invocation has different diagnostics from callback parameters.
/// Do not translate visibility, budget or argument failures to missing names.
pub(super) fn invalid_dynamic(
    callback: &Value,
    heap: &Heap,
    classes: &[Class],
    source: trace::Source<'_>,
    direct: bool,
    global: bool,
    class_scope: (Option<usize>, &[u64]),
    limit: usize,
) -> Result<ByteString, Error> {
    let make = |parts: &[&[u8]]| ByteString::from_slices(parts, limit, limit).map_err(Error::from);
    match callback {
        Value::Bytes(bytes) => {
            let name = bytes
                .as_bytes()
                .strip_prefix(b"\\")
                .unwrap_or(bytes.as_bytes());
            if let Some(builtin) = [
                b"extract".as_slice(),
                b"compact",
                b"get_defined_vars",
                b"func_get_args",
                b"func_num_args",
                b"func_get_arg",
            ]
            .iter()
            .find(|n| n.eq_ignore_ascii_case(name))
            {
                if global {
                    match *builtin {
                        b"func_get_args" | b"func_get_arg" => {
                            return make(&[builtin, b"() cannot be called from the global scope"])
                        }
                        b"func_num_args" => {
                            return make(&[
                                b"func_num_args() must be called from a function context",
                            ])
                        }
                        _ => {}
                    }
                }
                return make(&[b"Cannot call ", builtin, b"() dynamically"]);
            }
            if !direct {
                if let Some(i)=name.windows(2).position(|w|w==b"::"){
                    let owner=&name[..i];
                    heap.charge_class_work((1+MAX_CLASS_NAME)*classes.len())?;
                    if let Some(c)=source.layout.classes.iter().find(|n|n.as_bytes().eq_ignore_ascii_case(owner)){
                        return make(&[b"call_user_func(): Argument #1 ($callback) must be a valid callback, class ",c.as_bytes(),b" does not have a method \"",&name[i+2..],b"\""]);
                    }
                }
            }
            if direct {
                if let Some(split) = name.windows(2).position(|bytes| bytes == b"::") {
                    return invalid_direct_method(
                        &name[..split], &name[split + 2..], heap, classes, source, class_scope, limit,
                    );
                }
                return make(&[b"Call to undefined function ", name, b"()"]);
            }
        }
        Value::Array(table) => {
            let prefix = b"call_user_func(): Argument #1 ($callback) must be a valid callback, ";
            let invalid = |plain: &[u8], wrapped: &[u8]| {
                if direct {
                    make(&[plain])
                } else {
                    make(&[prefix, wrapped])
                }
            };
            if table.len() != 2 {
                return invalid(
                    b"Array callback must have exactly two elements",
                    b"array callback must have exactly two members",
                );
            }
            let (Some(owner), Some(method)) =
                (table.get(&ArrayKey::int(0)), table.get(&ArrayKey::int(1)))
            else {
                return invalid(
                    b"Array callback has to contain indices 0 and 1",
                    b"array callback has to contain indices 0 and 1",
                );
            };
            if !matches!(owner, Value::Object(_) | Value::Bytes(_)) {
                return invalid(
                    b"First array member is not a valid class name or object",
                    b"first array member is not a valid class name or object",
                );
            }
            let Value::Bytes(method) = method else {
                return invalid(
                    b"Second array member is not a valid method",
                    b"second array member is not a valid method",
                );
            };
            let member = method.as_bytes();
            if let (true, Value::Bytes(owner)) = (direct, owner) {
                return invalid_direct_method(owner.as_bytes(), member, heap, classes, source, class_scope, limit);
            }
            let class = match owner {
                Value::Object(id) => trace::object_name(heap, *id, Some(source.layout), classes)?,
                Value::Bytes(raw) => {
                    let name = raw.as_bytes().strip_prefix(b"\\").unwrap_or(raw.as_bytes());
                    heap.charge_class_work((1 + MAX_CLASS_NAME) * classes.len())?;
                    if name.eq_ignore_ascii_case(b"stdClass") {
                        b"stdClass".as_slice()
                    } else if let Some(c) = source
                        .layout
                        .classes
                        .iter()
                        .find(|c| c.as_bytes().eq_ignore_ascii_case(name))
                    {
                        c.as_bytes()
                    } else if direct {
                        return make(&[b"Class \"", name, b"\" not found"]);
                    } else {
                        return make(&[prefix, b"class \"", name, b"\" not found"]);
                    }
                }
                _ => return Err(Error::UnsupportedOperands),
            };
            heap.charge_class_work((1 + MAX_CLASS_NAME) * source.layout.bodies.len())?;
            if source.layout.bodies.iter().any(|body| {
                body.class
                    .and_then(|index| source.layout.classes.get(index))
                    .is_some_and(|name| name.as_bytes() == class)
                    && body.name.as_bytes().eq_ignore_ascii_case(member)
            }) {
                return Err(Error::UnsupportedOperands);
            }
            return if direct {
                make(&[b"Call to undefined method ", class, b"::", member, b"()"])
            } else {
                make(&[
                    prefix,
                    b"class ",
                    class,
                    b" does not have a method \"",
                    member,
                    b"\"",
                ])
            };
        }
        Value::Object(id) if direct => {
            let name = trace::object_name(heap, *id, Some(source.layout), classes)?;
            return make(&[b"Object of type ", name, b" is not callable"]);
        }
        Value::Null | Value::Undefined | Value::Bool(_) | Value::Int(_) | Value::Float(_) if direct => {
            let ty: &[u8] = match callback {
                Value::Null | Value::Undefined => b"null",
                Value::Bool(_) => b"bool",
                Value::Int(_) => b"int",
                Value::Float(_) => b"float",
                _ => return Err(Error::InvalidProgram),
            };
            return make(&[b"Value of type ", ty, b" is not callable"]);
        }
        Value::Null | Value::Undefined | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::Object(_) => {
            return make(&[b"call_user_func(): Argument #1 ($callback) must be a valid callback, no array or string given"]);
        }
        _ => {}
    }
    Err(Error::UnsupportedOperands)
}

pub(super) fn non_object_method(
    receiver: &Value,
    member: &[u8],
    limit: usize,
) -> Result<ByteString, Error> {
    let kind: &[u8] = match receiver {
        Value::Null | Value::Undefined => b"null",
        Value::Bool(false) => b"false",
        Value::Bool(true) => b"true",
        Value::Int(_) => b"int",
        Value::Float(_) => b"float",
        Value::Bytes(_) => b"string",
        Value::Array(_) => b"array",
        _ => return Err(Error::InvalidProgram),
    };
    Ok(ByteString::from_slices(
        &[b"Call to a member function ", member, b"() on ", kind],
        limit, limit,
    )?)
}

/// Only missing methods enter a trampoline. A declared method with the
/// wrong staticness or visibility must retain its own diagnostic.
pub(super) fn magic(
    callback: &Value,
    this: Option<ObjectId>,
    heap: &Heap,
    classes: &[Class],
    source: trace::Source<'_>,
    ancestors: &[u64],
    limits: Limits,
) -> Result<Option<(Target, ByteString)>, Error> {
    let (owner, receiver, member) = match callback {
        Value::Bytes(s) => {
            let raw = s.as_bytes();
            let Some(i) = raw.windows(2).position(|w| w == b"::") else {
                return Ok(None);
            };
            (&raw[..i], None, &raw[i + 2..])
        }
        Value::Array(a) if a.len() == 2 => {
            let Some(Value::Bytes(m)) = a.get(&ArrayKey::int(1)) else {
                return Ok(None);
            };
            match a.get(&ArrayKey::int(0)) {
                Some(Value::Bytes(c)) => (c.as_bytes(), None, m.as_bytes()),
                Some(Value::Object(id)) => (
                    trace::object_name(heap, *id, Some(source.layout), classes)?,
                    Some(*id),
                    m.as_bytes(),
                ),
                _ => return Ok(None),
            }
        }
        _ => return Ok(None),
    };
    let owner = owner.strip_prefix(b"\\").unwrap_or(owner);
    if member.len() > MAX_CLASS_NAME || owner.len() > MAX_CLASS_NAME {
        return Ok(None);
    }
    heap.charge_class_work((classes.len() + source.layout.bodies.len()) * (MAX_CLASS_NAME + 1))?;
    let Some(index) = classes
        .iter()
        .position(|c| c.name.as_bytes().eq_ignore_ascii_case(owner))
    else {
        return Ok(None);
    };
    let ancestry = *ancestors.get(index).ok_or(Error::InvalidProgram)?;
    let receiver=receiver.or(this.filter(|id|heap.object_class(*id).is_ok_and(|tag|usize::from(tag)==index+1)));
    let hook: &[u8] = if receiver.is_some() {
        b"__call"
    } else {
        b"__callStatic"
    };
    let mut best = None;
    for (function, b) in source.layout.bodies.iter().enumerate() {
        let Some(class) = b.class else { continue };
        if class >= classes.len() {
            return Err(Error::InvalidProgram);
        }
        if ancestry & (1u64 << class) == 0 {
            continue;
        }
        if b.name.as_bytes().eq_ignore_ascii_case(member) {
            return Ok(None);
        }
        if b.name.as_bytes().eq_ignore_ascii_case(hook)
            && b.is_static == receiver.is_none()
            && best.is_none_or(|(i, _)| i < class)
        {
            best = Some((class, function));
        }
    }
    let Some((_, function)) = best else {
        return Ok(None);
    };
    Ok(Some((
        Target {
            function,
            receiver,
            method: true,
            closure: None,
        },
        ByteString::from_bytes(member, limits.string_bytes)?,
    )))
}
