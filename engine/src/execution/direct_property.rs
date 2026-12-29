//! Scope-independent declared fields. A miss must leave the generic path untouched.
use super::{
    class_authority::{Field, Visibility},
    scalar,
    trace::Source,
    Class, Error, MAX_CLASS_NAME,
};
use crate::{ByteString, Heap, ObjectId, PackedValues, Value};

struct Access {
    slot: u8,
    descriptor_work: usize,
}

// A lexical private declaration may shadow the public field even when the
// latter is most derived. Require a unique name across the whole descriptor.
#[inline]
fn unique(properties: &[(ByteString, Value)], fields: &[Field], name: &[u8]) -> Option<Field> {
    if let ([(key, _)], [field]) = (properties, fields) {
        return (key.as_bytes() == name).then_some(*field);
    }
    let mut hits = properties
        .iter()
        .zip(fields)
        .filter(|((key, _), _)| key.as_bytes() == name);
    let (_, field) = hits.next()?;
    hits.next().is_none().then_some(*field)
}

#[inline]
fn resolve(
    heap: &Heap,
    id: ObjectId,
    name: &[u8],
    value: Option<&Value>,
    source: Source<'_>,
    classes: &[Class],
) -> Option<Access> {
    let index = usize::from(heap.object_class(id).ok()?).checked_sub(1)?;
    let fields = &source.layout.authority.types.get(index)?.fields;
    let props = &classes.get(index)?.properties;
    let field = unique(props, fields, name)?;
    if field.visibility != Visibility::Public || field.readonly || field.setter.is_some() {
        return None;
    }
    if let Some(v) = value {
        if !scalar(v) || !field.contract?.matches_exactly(v) {
            return None;
        }
    }
    Some(Access {
        slot: field.slot,
        descriptor_work: props.len().checked_mul(1 + MAX_CLASS_NAME)?,
    })
}

#[inline(never)]
pub(super) fn get(
    heap: &Heap,
    slots: &PackedValues,
    object: usize,
    name: &ByteString,
    source: Source<'_>,
    classes: &[Class],
) -> Result<Option<Value>, Error> {
    let Some(Value::Object(id)) = slots.get(object) else {
        return Ok(None);
    };
    let Some(access) = resolve(heap, *id, name.as_bytes(), None, source, classes) else {
        return Ok(None);
    };
    Ok(heap
        .direct_scalar(*id, name.as_bytes(), access.slot, access.descriptor_work)?
        .map(Value::share))
}

#[inline(never)]
pub(super) fn set(
    heap: &mut Heap,
    id: ObjectId,
    name: &ByteString,
    src: Option<&Value>,
    source: Source<'_>,
    classes: &[Class],
) -> Result<bool, Error> {
    let Some(v) = src else { return Ok(false) };
    let Some(access) = resolve(heap, id, name.as_bytes(), Some(v), source, classes) else {
        return Ok(false);
    };
    Ok(heap.store_direct_scalar(id, name, v, access.slot, access.descriptor_work)?)
}
