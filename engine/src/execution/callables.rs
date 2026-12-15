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
    owner: &[u8], member: &[u8], heap: &Heap, classes: &[Class],
    source: trace::Source<'_>, ancestors: &[u64],
) -> Result<Target, Error> {
    let owner = owner.strip_prefix(b"\\").unwrap_or(owner);
    if owner.len() > MAX_CLASS_NAME || member.len() > MAX_CLASS_NAME { return Err(Error::ResourceLimit); }
    let class_index = classes.iter().position(|class| class.name.as_bytes().eq_ignore_ascii_case(owner))
        .ok_or(Error::UnsupportedOperands)?;
    let ancestry = *ancestors.get(class_index).ok_or(Error::InvalidProgram)?;
    // Static methods are source-linked bodies, not instance method table entries.
    // Validate the entire bounded lookup cost before selecting the effective
    // declaration. Descendants override ancestors, including their access mode.
    heap.charge_class_work(source.layout.bodies.len()
        .checked_mul(1 + MAX_CLASS_NAME).ok_or(Error::ResourceLimit)?)?;
    let mut selected: Option<(usize, usize)> = None;
    for (function, body) in source.layout.bodies.iter().enumerate() {
        let Some(declaring_class) = body.class else { continue; };
        if declaring_class >= classes.len() { return Err(Error::InvalidProgram); }
        if ancestry & (1u64 << declaring_class) == 0
            || !body.name.as_bytes().eq_ignore_ascii_case(member) { continue; }
        if selected.is_none_or(|(_, owner)| declaring_class > owner) {
            selected = Some((function, declaring_class));
        }
    }
    let (function, _) = selected.ok_or(Error::UnsupportedOperands)?;
    let body = source.layout.bodies.get(function).ok_or(Error::InvalidProgram)?;
    if !body.is_static { return Err(Error::UnsupportedOperands); }
    // Visibility is checked by the shared method-authority gate before a frame
    // is entered. An inaccessible override never falls back to its ancestor.
    Ok(Target { function, receiver: None, method: true, closure: None })
}

fn object_method(
    receiver: ObjectId, member: &[u8], heap: &Heap, classes: &[Class],
    source: trace::Source<'_>, scope: Option<usize>, ancestors: &[u64], limits: Limits,
) -> Result<Target, Error> {
    if member.len() > MAX_CLASS_NAME { return Err(Error::ResourceLimit); }
    let name = ByteString::from_bytes(member, limits.string_bytes)?;
    let target = classes::resolve_method(heap, receiver, &name, classes, Some(source), scope, ancestors)?;
    let classes::MethodTarget::User(function) = target else { return Err(Error::UnsupportedOperands); };
    let body = source.layout.bodies.get(function).ok_or(Error::InvalidProgram)?;
    if body.is_static { return Err(Error::UnsupportedOperands); }
    Ok(Target { function, receiver: Some(receiver), method: true, closure: None })
}

pub(super) fn resolve(
    callback: &Value, heap: &Heap, classes: &[Class], source: trace::Source<'_>,
    scope: Option<usize>, ancestors: &[u64], limits: Limits,
) -> Result<Target, Error> {
    match callback {
        Value::Bytes(bytes) => {
            let name = bytes.as_bytes().strip_prefix(b"\\").unwrap_or(bytes.as_bytes());
            if let Some(split) = name.windows(2).position(|bytes| bytes == b"::") {
                return class_method(&name[..split], &name[split + 2..], heap, classes, source, ancestors);
            }
            let work = source.layout.bodies.len().checked_mul(
                1usize.checked_add(name.len()).ok_or(Error::ResourceLimit)?
            ).ok_or(Error::ResourceLimit)?;
            heap.charge_class_work(work)?;
            let function = source.layout.bodies.iter().position(|body| {
                body.class.is_none() && body.name.as_bytes() != b"{closure}"
                    && body.name.as_bytes().eq_ignore_ascii_case(name)
            }).ok_or(Error::UnsupportedOperands)?;
            Ok(Target { function, receiver: None, method: false, closure: None })
        },
        Value::Object(id) => match heap.closure_function(*id)? {
            Some(function) => Ok(Target { function, receiver: None, method: false, closure: Some(*id) }),
            None => object_method(*id, b"__invoke", heap, classes, source, scope, ancestors, limits),
        },
        Value::Array(array) => {
            if array.len() != 2 { return Err(Error::UnsupportedOperands); }
            let owner = array.get(&ArrayKey::int(0)).ok_or(Error::UnsupportedOperands)?;
            let method = array.get(&ArrayKey::int(1)).ok_or(Error::UnsupportedOperands)?;
            let Value::Bytes(method) = method else { return Err(Error::UnsupportedOperands); };
            match owner {
                Value::Object(id) => object_method(*id, method.as_bytes(), heap, classes, source, scope, ancestors, limits),
                Value::Bytes(class) => class_method(class.as_bytes(), method.as_bytes(), heap, classes, source, ancestors),
                _ => Err(Error::UnsupportedOperands),
            }
        },
        _ => Err(Error::UnsupportedOperands),
    }
}
