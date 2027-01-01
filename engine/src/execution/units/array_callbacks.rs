//! Argument validation and traversal for native array mapping and filtering.
use super::callback_contracts::{CallbackParameter, CallbackReceiver};
use super::*;

impl Request {
    pub(super) fn map_array(&mut self, frame: &Frame, args: &[V], line: Option<u32>) -> R<V> {
        let [callback, first, rest @ ..] = args else {
            return self.native_exception("ArgumentCountError", format!(
                "array_map() expects at least 2 arguments, {} given", args.len(),
            ));
        };
        let callable = self.array_callback(frame, "array_map", 1, Some(callback), line)?;
        let mut lists = Vec::with_capacity(1 + rest.len());
        for (index, array) in std::iter::once(first).chain(rest).enumerate() {
            let parameter = if index == 0 { " ($array)" } else { "" };
            self.require_array("array_map", index + 2, parameter, array)?;
            lists.push(values(array)?);
        }
        if rest.is_empty() {
            let Some(callable) = callable else {
                return Ok(first.share());
            };
            let mut result = self.array();
            for (key_value, value) in lists.remove(0) {
                let output = self.invoke_array_callback(
                    frame, &callable, vec![self.array_callback_value(&value)?], line,
                )?;
                result.set(key(&key_value)?, output).map_err(|_| "array map")?;
            }
            return Ok(V::Array(result));
        }
        let size = lists.iter().map(Vec::len).max().unwrap_or(0);
        self.work = self.work.checked_sub(size.saturating_mul(lists.len())).ok_or("map budget")?;
        let mut result = self.array();
        for index in 0..size {
            let mut row = Vec::with_capacity(lists.len());
            for list in &lists {
                row.push(match list.get(index) {
                    Some((_, value)) if callable.is_some() => self.array_callback_value(value)?,
                    Some((_, value)) => value.share(),
                    None => V::Null,
                });
            }
            let output = match &callable {
                Some(callable) => self.invoke_array_callback(frame, callable, row, line)?,
                None => self.list(&row)?,
            };
            result.append(output).map_err(|_| "array map")?;
        }
        Ok(V::Array(result))
    }

    pub(super) fn filter_array(&mut self, frame: &Frame, args: &[V], line: Option<u32>) -> R<V> {
        let [array, options @ ..] = args else {
            return self.native_exception("ArgumentCountError", "array_filter() expects at least 1 argument, 0 given".into());
        };
        if options.len() > 2 {
            return self.native_exception("ArgumentCountError", format!(
                "array_filter() expects at most 3 arguments, {} given", args.len(),
            ));
        }
        self.require_array("array_filter", 1, " ($array)", array)?;
        let callable = self.array_callback(frame, "array_filter", 2, options.first(), line)?;
        let mode = self.array_filter_mode(frame, options.get(1), line)?;
        let mut result = self.array();
        for (key_value, value) in values(array)? {
            let argument = self.array_callback_value(&value)?;
            let keep = match &callable {
                Some(callable) => {
                    let args = match mode {
                        1 => vec![argument, key_value.share()],
                        2 => vec![key_value.share()],
                        _ => vec![argument],
                    };
                    yes(&self.invoke_array_callback(frame, callable, args, line)?)?
                }
                None => yes(&argument)?,
            };
            if keep {
                result.set(key(&key_value)?, value).map_err(|_| "array filter")?;
            }
        }
        Ok(V::Array(result))
    }

    fn array_filter_mode(&mut self, frame: &Frame, value: Option<&V>, line: Option<u32>) -> R<i64> {
        let Some(value) = value else { return Ok(0); };
        if let V::Int(mode) = value { return Ok(*mode); }
        if !self.call_trace.scope_strict(&frame.ctx) {
            if matches!(value, V::Null) {
                self.unit_deprecation_at(frame, line,
                    "array_filter(): Passing null to parameter #3 ($mode) of type int is deprecated")?;
                return Ok(0);
            }
            if let Ok(mode) = super::super::integer_coercion::parameter(value, OUTPUT_LIMIT) {
                return Ok(mode);
            }
        }
        let actual = self.value_type(value)?;
        self.native_exception("TypeError", format!(
            "array_filter(): Argument #3 ($mode) must be of type int, {actual} given",
        ))
    }

    fn require_array(&mut self, operation: &str, index: usize, parameter: &str, value: &V) -> R<()> {
        if matches!(value, V::Array(_)) {
            return Ok(());
        }
        let actual = self.value_type(value)?;
        self.native_exception("TypeError", format!(
            "{operation}(): Argument #{index}{parameter} must be of type array, {actual} given",
        ))
    }

    fn array_callback<'a>(
        &mut self,
        frame: &Frame,
        operation: &'static str,
        index: u8,
        callback: Option<&'a V>,
        line: Option<u32>,
    ) -> R<Option<ArrayCallback<'a>>> {
        let Some(callback) = callback.filter(|value| !matches!(value, V::Null)) else {
            return Ok(None);
        };
        let parameter = CallbackParameter { function: Some(operation), index, nullable: true };
        let receiver = self.validate_callback(frame, callback, parameter, line)?;
        Ok(Some(ArrayCallback { operation, callback, receiver }))
    }

    fn array_callback_value(&self, value: &V) -> R<V> {
        self.heap.dereference(value).map(V::share).map_err(|_| "array callback reference".into())
    }

    fn invoke_array_callback(
        &mut self,
        frame: &Frame,
        callable: &ArrayCallback<'_>,
        args: Vec<V>,
        line: Option<u32>,
    ) -> R<V> {
        self.invoke_validated_callback(
            frame, callable.callback, args.into(), line, callable.operation, &callable.receiver,
        )
    }
}

struct ArrayCallback<'a> {
    operation: &'static str,
    callback: &'a V,
    receiver: CallbackReceiver,
}
