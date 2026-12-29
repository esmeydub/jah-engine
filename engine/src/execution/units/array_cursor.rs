//! The PHP array cursor belongs to its value, including when that value is
//! reached through a variable reference or a native callback.
use super::*;

pub(super) fn mutable_array_builtin(name: &str) -> bool {
    ["next", "prev", "end", "reset", "array_push"].iter().any(|builtin| name.eq_ignore_ascii_case(builtin))
}

impl Request {
    pub(super) fn is_mutable_array_callable(&self, value: &V) -> bool {
        if let V::Object(id) = value {
            return self.named_callbacks.get(id).is_some_and(|(_, name)| mutable_array_builtin(name));
        }
        string(value).is_ok_and(|name| mutable_array_builtin(&name))
    }

    pub(super) fn mutable_array_arguments(&mut self, frame: &mut Frame, args: &Tokens) -> R<call_arguments::Arguments> {
        let mut parts = parts(args);
        let Some(first) = parts.next() else { return Ok(call_arguments::Arguments::default()) };
        let mut values = vec![self.bind_argument(frame, first)?];
        for expression in parts {
            values.push(self.eval(frame, expression)?);
        }
        Ok(values.into())
    }

    pub(super) fn read_array_cursor(&mut self, name: &str, argument: &V) -> R<V> {
        let value = self.heap.dereference(argument).map_err(|_| "array cursor value")?;
        let V::Array(array) = value else {
            let actual = self.value_type(value)?;
            return self.native_exception("TypeError", format!("{name}(): Argument #1 ($array) must be of type array, {actual} given"));
        };
        if name == "key" {
            return match array.entry(array.cursor()) {
                None => Ok(V::Null),
                Some((key, _)) => match key.as_int() {
                    Some(index) => Ok(V::Int(index)),
                    None => ByteString::from_bytes(key.as_bytes().ok_or("array cursor key")?, OUTPUT_LIMIT)
                        .map(V::Bytes).map_err(|_| "array cursor key".into()),
                },
            };
        }
        array.value_at(array.cursor()).map_or(Ok(V::Bool(false)), |value| self.dynamic_return(value.share()))
    }

    pub(super) fn call_array_cursor(&mut self, name: &str, mut arguments: Vec<V>) -> R<V> {
        let Some(argument) = arguments.first() else {
            let pattern = if name == "array_push" { "at least 1 argument" } else { "exactly 1 argument" };
            return self.native_exception("ArgumentCountError", format!("{name}() expects {pattern}, 0 given"));
        };
        let V::Reference(cell) = *argument else {
            return self.raise_error(format!("{name}(): Argument #1 ($array) could not be passed by reference"));
        };
        let original = self.heap.dereference(argument).map_err(|_| "array cursor input")?.share();
        let V::Array(mut array) = original else {
            let actual = self.value_type(&original)?;
            return self.native_exception("TypeError", format!("{name}(): Argument #1 ($array) must be of type array, {actual} given"));
        };
        if name.eq_ignore_ascii_case("array_push") {
            self.work = self.work.checked_sub(arguments.len()).ok_or("array push work")?;
            for value in arguments.drain(1..) {
                array.append(value).map_err(|_| "array push")?;
            }
            let count = array.len() as i64;
            self.assign_tracked_reference(cell, &V::Array(array))?;
            return Ok(V::Int(count));
        }
        if arguments.len() != 1 {
            return self.native_exception("ArgumentCountError", format!("{name}() expects exactly 1 argument, {} given", arguments.len()));
        }
        let operation = super::super::Sequence::named(name.to_ascii_lowercase().as_bytes()).ok_or("array cursor operation")?;
        let (result, changed) = super::super::sequence::apply(
            operation, &[V::Array(array)], self.mode, OUTPUT_LIMIT, &mut self.work, &self.heap,
        ).map_err(|error| format!("array cursor {error:?}"))?;
        self.assign_tracked_reference(cell, &changed.ok_or("array cursor update")?)?;
        self.dynamic_return(result)
    }
}
