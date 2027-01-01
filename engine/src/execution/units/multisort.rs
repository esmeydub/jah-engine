//! Parallel stable array sorting. Each column retains its string keys.
use super::*;
use crate::ReferenceId;
use std::cmp::Ordering;

struct Column {
    cells: Vec<(V, V)>,
    destination: Option<ReferenceId>,
    direction: Option<bool>,
    sort_type: Option<i64>,
}

impl Request {
    pub(super) fn array_multisort_expression(&mut self, frame: &mut Frame, operands: &Tokens) -> R<V> {
        let mut provided = Vec::new();
        for tokens in parts(operands) {
            let expression = if s(tokens,1) == ":" && s(tokens,0) == "array" && provided.is_empty() {
                &tokens[2..]
            } else {
                tokens
            };
            let named_source = s(expression, 0).starts_with('$') && s(expression, 0) != "$this";
            let addressable = named_source && expression[1..].iter().all(|token| token.s() == "[")
                || expression.len() >= 3 && s(expression, expression.len() - 2) == "->";
            let value = if addressable { self.bind_argument(frame, expression)? } else { self.eval(frame, expression)? };
            provided.push(value);
        }
        self.array_multisort(frame, provided)
    }

    pub(super) fn invoke_named_multisort(
        &mut self, frame: &Frame, mut args: call_arguments::Arguments,
    ) -> R<V> {
        if let Some(index) = args.named.iter().position(|(parameter, _)| parameter == "array") {
            if !args.values.is_empty() {
                return self.raise_error("Named parameter $array overwrites previous argument".into());
            }
            args.values.push(args.named.remove(index).1);
        }
        if args.named.is_empty() {
            return self.array_multisort(frame, args.values);
        }
        let mut context = Context::default();
        context.function = "array_multisort".into();
        context.method = context.function.clone();
        let supplied = args.values.iter().map(V::share).collect::<Vec<_>>().into();
        self.call_trace.enter_named(&context, None, supplied, args.named)?;
        let result = if args.values.is_empty() {
            self.native_exception("ArgumentCountError", "array_multisort() expects at least 1 argument, 0 given".into())
        } else {
            self.native_exception("ArgumentCountError", "array_multisort() does not accept unknown named parameters".into())
        };
        self.call_trace.leave();
        result
    }

    pub(super) fn array_multisort(&mut self, frame: &Frame, args: Vec<V>) -> R<V> {
        if args.is_empty() {
            return self.native_exception("ArgumentCountError", "array_multisort() expects at least 1 argument, 0 given".into());
        }
        let mut columns: Vec<Column> = Vec::new();
        for (index, input) in args.iter().enumerate() {
            let value = self.dynamic_return(input.share())?;
            match value {
                V::Array(array) => {
                    if columns.first().is_some_and(|first| first.cells.len() != array.len()) {
                        return self.native_exception("ValueError", "Array sizes are inconsistent".into());
                    }
                    let destination = if let V::Reference(id) = input { Some(*id) } else { None };
                    self.work = self.work.checked_sub(array.len()).ok_or("multisort column budget")?;
                    columns.push(Column { cells: values(&V::Array(array))?, destination, direction: None, sort_type: None });
                }
                V::Int(flag) if !columns.is_empty() => {
                    let column = columns.last_mut().ok_or("multisort column")?;
                    let valid = match flag {
                        3 | 4 => column.direction.replace(flag == 3).is_none(),
                        0 | 1 | 2 | 6 | 10 | 14 => column.sort_type.replace(flag).is_none(),
                        _ => false,
                    };
                    if !valid {
                        return self.native_exception("TypeError", format!(
                            "array_multisort(): Argument #{} must be a valid sort flag", index + 1,
                        ));
                    }
                }
                _ => {
                    let actual = self.value_type(&value)?;
                    let required = if index == 0 { "an array" } else { "an array or a sort flag" };
                    return self.native_exception("TypeError", format!(
                        "array_multisort(): Argument #{} must be {required}, {actual} given", index + 1,
                    ));
                }
            }
        }
        let count = columns.first().ok_or("multisort column")?.cells.len();
        let mut context = Context::default();
        context.function = "array_multisort".into();
        context.method = "array_multisort".into();
        self.call_trace.enter(&context, None, args.into())?;
        let result = self.sort_columns(frame, count, columns);
        self.call_trace.leave();
        result
    }

    fn sort_columns(&mut self, frame: &Frame, count: usize, columns: Vec<Column>) -> R<V> {
        let order = super::array_sort::stable_indices(count, |a,b| {
            for column in &columns {
                self.work = self.work.checked_sub(1).ok_or("multisort comparison budget")?;
                let left = self.dynamic_return(column.cells[a].1.share())?;
                let right = self.dynamic_return(column.cells[b].1.share())?;
                let result = self.sort_order(frame, column.sort_type.unwrap_or(0), left, right)?;
                if result != Ordering::Equal {
                    return Ok(if column.direction == Some(true) { result.reverse() } else { result });
                }
            }
            Ok(Ordering::Equal)
        })?;
        let mut results = Vec::new();
        for column in columns {
            if let Some(destination) = column.destination {
                let mut output = self.array();
                for &index in &order {
                    let (key_value, value) = &column.cells[index];
                    if matches!(key_value, V::Int(_)) {
                        output.append(value.share()).map_err(|_| "multisort value")?;
                    } else {
                        output.set(key(key_value)?, value.share()).map_err(|_| "multisort key")?;
                    }
                }
                results.push((destination, output));
            }
        }
        for (destination, output) in results {
            self.assign_tracked_reference(destination, &V::Array(output))?;
        }
        Ok(V::Bool(true))
    }
}
