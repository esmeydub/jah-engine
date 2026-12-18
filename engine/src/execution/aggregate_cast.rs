use super::*;
pub(super) fn cast_object(heap: &mut Heap, input: &Value, limit: usize) -> Result<Value, Error> {
    if let Value::Object(_) = input {
        return Ok(input.share());
    }
    let id = heap.object()?;
    match input {
        Value::Null => {}
        Value::Array(table) => {
            for i in 0..table.len() {
                let (key, value) = table.entry(i).ok_or(Error::InvalidProgram)?;
                let mut buf = [0; 20];
                let raw = if let Some(n) = key.as_int() {
                    integer_bytes(n, &mut buf)
                } else {
                    key.as_bytes().ok_or(Error::InvalidProgram)?
                };
                heap.charge_class_work(raw.len() + 1)?;
                let name = ByteString::from_bytes(raw, limit)?;
                if let Value::Reference(cell) = value {
                    heap.bind_property(id, &name, *cell)?;
                } else {
                    heap.set_property(id, &name, value)?;
                }
            }
        }
        _ => heap.set_property(id, &ByteString::from_bytes(b"scalar", limit)?, input)?,
    }
    Ok(Value::Object(id))
}
pub(super) fn cast_array(
    heap: &Heap,
    input: &Value,
    source: Option<trace::Source<'_>>,
    mode: ArrayMode,
    limit: usize,
) -> Result<Value, Error> {
    let mut out = empty_array(mode);
    match input {
        Value::Array(_) => return Ok(input.share()),
        Value::Null => {}
        Value::Object(id) if heap.closure_function(*id)?.is_none() => {
            let (tag, fields) = heap.comparison_fields(*id)?;
            let info = usize::from(tag)
                .checked_sub(1)
                .and_then(|n| source.and_then(|s| s.layout.authority.types.get(n)));
            for (i, (name, value)) in fields.iter().enumerate() {
                if matches!(value, Value::Undefined) {
                    continue;
                }
                let decl = info.and_then(|t| t.fields.get(i));
                let prefix = match decl {
                    Some(f) if f.visibility == class_authority::Visibility::Private => Some(
                        source
                            .and_then(|s| s.layout.classes.get(f.owner))
                            .ok_or(Error::InvalidProgram)?
                            .as_bytes(),
                    ),
                    Some(f) if f.visibility == class_authority::Visibility::Protected => {
                        Some(b"*".as_slice())
                    }
                    _ => None,
                };
                let mangled;
                let bytes = if let Some(owner) = prefix {
                    mangled = ByteString::from_slices(
                        &[b"\0", owner, b"\0", name.as_bytes()],
                        limit,
                        limit,
                    )?;
                    mangled.as_bytes()
                } else {
                    name.as_bytes()
                };
                heap.charge_class_work(bytes.len() + 1)?;
                out.set(ArrayKey::bytes(bytes), value.share())
                    .map_err(|(e, _)| e)?;
            }
        }
        _ => {
            out.append(input.share()).map_err(|(e, _)| e)?;
        }
    }
    Ok(Value::Array(out))
}
