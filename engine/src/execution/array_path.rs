//! Nested mutation and bounded path materialization. Publish only after success.
use super::{array_key, read, ArrayMode, Error, ARRAY_ENTRIES};
use crate::{ArrayKey, DataError, Heap, PackedValues, PhpArray, Value};

pub(super) enum PathKeys {
    Empty,
    One(ArrayKey),
    Many(Vec<ArrayKey>),
}
impl std::ops::Deref for PathKeys {
    type Target = [ArrayKey];
    fn deref(&self) -> &Self::Target {
        match self {
            Self::Empty => &[],
            Self::One(k) => std::slice::from_ref(k),
            Self::Many(v) => v,
        }
    }
}

pub(super) fn false_on_write_path(mut target: &Value, parents: &[ArrayKey]) -> bool {
    for key in parents {
        match target {
            Value::Bool(false) => return true,
            Value::Array(array) => {
                let Some(child) = array.get(key) else { return false };
                target = child;
            }
            _ => return false,
        }
    }
    matches!(target, Value::Bool(false))
}

// Rebuild only the selected path; publish a child after its write succeeds.
pub(super) fn empty_array(mode: ArrayMode) -> PhpArray {
    match mode {
        ArrayMode::Contiguous => PhpArray::new(ARRAY_ENTRIES),
        ArrayMode::Segmented => PhpArray::new_segmented(ARRAY_ENTRIES),
    }
}
fn set_path(
    a: &mut PhpArray,
    parents: &[ArrayKey],
    key: Option<ArrayKey>,
    mut v: Value,
    mode: ArrayMode,
) -> Result<(), Error> {
    if !parents.is_empty() {
        if let Some(k) = &key {
            if a.try_replace_scalar_path(parents, k, &mut v) {
                return Ok(());
            }
        }
    }
    set_path_rebuild(a, parents, key, v, mode)
}
fn set_path_rebuild(
    a: &mut PhpArray,
    parents: &[ArrayKey],
    key: Option<ArrayKey>,
    v: Value,
    mode: ArrayMode,
) -> Result<(), Error> {
    if let Some((first, rest)) = parents.split_first() {
        let mut child = match a.get(first) {
            Some(Value::Bytes(_)) if rest.is_empty() && key.is_none() => {
                return Err(Error::StringAppend)
            }
            Some(Value::Array(child)) => child.share(),
            None | Some(Value::Null | Value::Bool(false)) => empty_array(mode),
            _ => return Err(Error::UnsupportedOperands),
        };
        set_path_rebuild(&mut child, rest, key, v, mode)?;
        a.set(first.clone(), Value::Array(child))
            .map_err(|(e, _)| Error::Data(e))?;
    } else if let Some(k) = key {
        a.set(k, v).map_err(|(e, _)| Error::Data(e))?;
    } else {
        a.append(v).map_err(|(e, _)| Error::Data(e))?;
    }
    Ok(())
}
pub(super) fn set_array_value(
    target: &mut Value,
    parents: &[ArrayKey],
    key: Option<ArrayKey>,
    v: Value,
    mode: ArrayMode,
) -> Result<(), Error> {
    match target {
        Value::Array(a) => set_path(a, parents, key, v, mode),
        Value::Bytes(_) if parents.is_empty() && key.is_none() => Err(Error::StringAppend),
        Value::Undefined | Value::Null | Value::Bool(false) => {
            let mut a = empty_array(mode);
            set_path(&mut a, parents, key, v, mode)?;
            *target = Value::Array(a);
            Ok(())
        }
        _ => Err(Error::UnsupportedOperands),
    }
}
// Missing/null ancestors are a no-op; rebuild a path only when something was removed.
pub(super) fn unset_path(a: &mut PhpArray, keys: &[ArrayKey]) -> Result<bool, Error> {
    if let Some((key, parents)) = keys.split_last() {
        if !parents.is_empty() {
            if let Some(result) = a.try_remove_scalar_path(parents, key) {
                return Ok(result?);
            }
        }
    }
    unset_path_rebuild(a, keys)
}
fn unset_path_rebuild(a: &mut PhpArray, keys: &[ArrayKey]) -> Result<bool, Error> {
    let (first, rest) = keys.split_first().ok_or(Error::InvalidProgram)?;
    if rest.is_empty() {
        return Ok(a.remove(first)?.is_some());
    }
    let mut child = match a.get(first) {
        Some(Value::Array(child)) => child.share(),
        None | Some(Value::Null | Value::Bool(false)) => return Ok(false),
        _ => return Err(Error::UnsupportedOperands),
    };
    if !unset_path_rebuild(&mut child, rest)? {
        return Ok(false);
    }
    a.set(first.clone(), Value::Array(child))
        .map_err(|(e, _)| Error::Data(e))?;
    Ok(true)
}
pub(super) fn unset_array_value(target: &mut Value, keys: &[ArrayKey]) -> Result<(), Error> {
    match target {
        Value::Array(a) => {
            unset_path(a, keys)?;
            Ok(())
        }
        Value::Null | Value::Undefined | Value::Bool(false) => Ok(()),
        _ => Err(Error::UnsupportedOperands),
    }
}
/// Locate the unsupported receiver after a failed removal to report PHP's
/// error without modifying the path or coercing its keys a second time.
pub(super) fn unset_receiver_error(
    mut target: &Value,
    mut keys: &[ArrayKey],
    heap: &Heap,
    layout: Option<&super::trace::Layout>,
    classes: &[super::Class],
    limit: usize,
) -> Result<crate::ByteString, Error> {
    loop {
        match target {
            Value::Array(array) if keys.len() > 1 => {
                target = array.get(&keys[0]).ok_or(Error::UnsupportedOperands)?;
                keys = &keys[1..];
            }
            Value::Object(id) => {
                let class = super::trace::object_name(heap, *id, layout, classes)?;
                return Ok(crate::ByteString::from_slices(
                    &[b"Cannot use object of type ", class, b" as array"], limit, limit,
                )?);
            }
            _ => {
                let message: &[u8] = match target {
                    Value::Bytes(_) if keys.len() == 1 => b"Cannot unset string offsets",
                    Value::Bytes(_) => b"Cannot use string offset as an array",
                    Value::Bool(true) | Value::Int(_) | Value::Float(_) => {
                        b"Cannot unset offset in a non-array variable"
                    }
                    _ => return Err(Error::UnsupportedOperands),
                };
                return Ok(crate::ByteString::from_bytes(message, limit)?);
            }
        }
    }
}

pub(super) fn read_keys(
    heap: &Heap,
    slots: &PackedValues,
    keys: &[usize],
) -> Result<PathKeys, Error> {
    match keys {
        [] => return Ok(PathKeys::Empty),
        [one] => return Ok(PathKeys::One(array_key(read(heap, slots, *one)?)?)),
        _ => {}
    }
    let mut path = Vec::new();
    path.try_reserve_exact(keys.len())
        .map_err(|_| Error::Data(DataError::AllocationFailed))?;
    for k in keys {
        path.push(array_key(read(heap, slots, *k)?)?);
    }
    Ok(PathKeys::Many(path))
}
