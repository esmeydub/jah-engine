//! Diagnostics for native functions that require a string parameter.
use super::{trace, ByteString, Class, Error, Heap, Value};

pub(super) fn string_argument_type_error(
    function: &[u8],
    parameter: &[u8],
    value: &Value,
    heap: &Heap,
    source: Option<trace::Source<'_>>,
    classes: &[Class],
    limit: usize,
) -> Result<ByteString, Error> {
    let actual: &[u8] = match value {
        Value::Null => b"null",
        Value::Bool(_) => b"bool",
        Value::Int(_) => b"int",
        Value::Float(_) => b"float",
        Value::Bytes(_) => b"string",
        Value::Array(_) => b"array",
        Value::Object(id) => trace::object_name(heap, *id, source.map(|context| context.layout), classes)?,
        _ => return Err(Error::UnsupportedOperands),
    };
    Ok(ByteString::from_slices(
        &[function, b"(): Argument #1 ($", parameter, b") must be of type string, ", actual, b" given"],
        limit, limit,
    )?)
}
