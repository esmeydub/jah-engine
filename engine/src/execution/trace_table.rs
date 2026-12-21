//! Capture call-site metadata and dereferenced arguments in ordinary COW
//! arrays. No references to the live VM register windows escape.
use super::*;
fn field(row: &mut PhpArray, key: &[u8], value: Value) -> Result<(), Error> {
    row.set(ArrayKey::bytes(key), value).map_err(|(e, _)| e)?;
    Ok(())
}
fn copy(heap: &Heap, v: &Value) -> Result<Value, Error> {
    match heap.dereference(v)? {
        Value::Undefined => Ok(Value::Null),
        v => Ok(v.share()),
    }
}
pub(super) fn capture(
    source: trace::Source<'_>,
    active: trace::Active<'_>,
    stack: &[SavedFrame<'_>],
    heap: &Heap,
    flags: i64,
    cap: usize,
    mode: ArrayMode,
    limit: usize,
    work: &mut usize,
) -> Result<Value, Error> {
    let mut rows = empty_array(mode);
    let (mut current, mut slots) = (active.body, active.slots);
    for caller in stack.iter().rev().take(cap) {
        let body = source
            .layout
            .bodies
            .get(current.ok_or(Error::InvalidProgram)?)
            .ok_or(Error::InvalidProgram)?;
        let pc = caller.resume.checked_sub(1).ok_or(Error::InvalidProgram)?;
        let site =
            trace::site(source.layout, caller.trace_body, pc).ok_or(Error::InvalidProgram)?;
        *work = work
            .checked_sub(128 + source.file.len() + body.name.len() + body.params)
            .ok_or(Error::ResourceLimit)?;
        let mut row = empty_array(mode);
        field(
            &mut row,
            b"file",
            Value::Bytes(ByteString::from_bytes(source.file, limit)?),
        )?;
        field(&mut row, b"line", Value::Int(i64::from(site.line)))?;
        let name = match trace::closure_name(body, source, limit, work)? {
            Some(name) => name,
            None => ByteString::from_bytes(source.layout.display_name(body), limit)?,
        };
        field(&mut row, b"function", Value::Bytes(name))?;
        let receiver = body.class.is_some() && !body.is_static;
        if let Some(owner) = body.class {
            let class = source
                .layout
                .classes
                .get(owner)
                .ok_or(Error::InvalidProgram)?;
            field(&mut row, b"class", Value::Bytes(class.share()))?;
            if receiver && flags & 1 != 0 {
                field(
                    &mut row,
                    b"object",
                    copy(heap, slots.get(0).ok_or(Error::InvalidSlot)?)?,
                )?;
            }
            field(
                &mut row,
                b"type",
                Value::Bytes(ByteString::from_bytes(
                    if receiver { b"->" } else { b"::" },
                    limit,
                )?),
            )?;
        }
        if flags & 2 == 0 {
            let offset = usize::from(receiver);
            let fixed = body
                .params
                .checked_sub(offset + usize::from(body.variadic))
                .ok_or(Error::InvalidProgram)?;
            let mut args = empty_array(mode);
            for i in 0..site.supplied.min(fixed) {
                args.append(copy(
                    heap,
                    slots.get(offset + i).ok_or(Error::InvalidSlot)?,
                )?)
                .map_err(|(e, _)| e)?;
            }
            if body.variadic {
                let Value::Array(rest) = slots.get(offset + fixed).ok_or(Error::InvalidSlot)?
                else {
                    return Err(Error::InvalidProgram);
                };
                for i in 0..rest.len() {
                    let (key, value) = rest.entry(i).ok_or(Error::InvalidProgram)?;
                    *work = work
                        .checked_sub(1 + key.as_bytes().map_or(0, |k| k.len()))
                        .ok_or(Error::ResourceLimit)?;
                    let v = copy(heap, value)?;
                    if key.as_int().is_some() {
                        args.append(v).map_err(|(e, _)| e)?;
                    } else {
                        args.set(key, v).map_err(|(e, _)| e)?;
                    }
                }
            }
            field(&mut row, b"args", Value::Array(args))?;
        }
        rows.append(Value::Array(row)).map_err(|(e, _)| e)?;
        slots = &caller.slots;
        current = caller.trace_body;
    }
    Ok(Value::Array(rows))
}
