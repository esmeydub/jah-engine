//! Request-local stable array sorting with bounded work and fallible callbacks.
use super::*;
use std::cmp::Ordering;

pub(super) fn is_sort(name: &str) -> bool {
    matches!(name, "sort" | "rsort" | "asort" | "arsort" | "natsort" | "natcasesort" | "usort" | "uasort" | "uksort")
}

impl Request {
    pub(super) fn sort_array_expression(&mut self, frame: &mut Frame, name: &str, expression: &Tokens) -> R<V> {
        let mut operands = parts(expression);
        let first = operands.next().ok_or("array sort first argument")?;
        let reference = self.bind_argument(frame, first)?;
        let settings = operands.next().map(|operand| self.eval(frame, operand)).transpose()?;
        if operands.next().is_some() {
            return self.native_exception("ArgumentCountError", format!("{name}() expects at most 2 arguments"));
        }
        self.sort_and_replace(frame, name, reference, settings)
    }

    pub(super) fn sort_array_indirect(
        &mut self, frame: &Frame, name: &str, operands: Vec<V>, line: Option<u32>,
    ) -> R<V> {
        let mut operands = operands.into_iter();
        let value = operands.next().ok_or("array sort first argument")?;
        if !matches!(value, V::Reference(_)) {
            self.unit_warning(frame, line, &format!(
                "{name}(): Argument #1 ($array) must be passed by reference, value given",
            ))?;
        }
        let settings = operands.next();
        if operands.next().is_some() {
            return self.native_exception("ArgumentCountError", format!("{name}() expects at most 2 arguments"));
        }
        self.sort_and_replace(frame, name, value, settings)
    }

    fn sort_and_replace(&mut self, frame: &Frame, name: &str, binding: V, settings: Option<V>) -> R<V> {
        let source = self.dynamic_return(binding.share())?;
        if !matches!(source,V::Array(_)) {
            let actual = self.value_type(&source)?;
            return self.native_exception("TypeError", format!("{name}(): Argument #1 ($array) must be of type array, {actual} given"));
        }
        let callback = if matches!(name, "usort" | "uasort" | "uksort") {
            let Some(value) = settings.as_ref() else {
                return self.native_exception("ArgumentCountError", format!("{name}() expects exactly 2 arguments, 1 given"));
            };
            if !self.callable(value) {
                return self.native_exception("TypeError", format!("{name}(): Argument #2 ($callback) must be a valid callback"));
            }
            Some(value)
        } else {
            None
        };
        let mode = match (callback, name, &settings) {
            (Some(_), _, _) | (_, _, None) => 0,
            (_, _, Some(V::Int(flags))) if matches!(flags, 0 | 1 | 2 | 6 | 10 | 14) => *flags,
            _ => return self.native_exception("ValueError", format!("{name}(): Invalid sort flags")),
        };
        let mode = match name {
            "natsort" => 6,
            "natcasesort" => 14,
            _ => mode,
        };
        let descending = matches!(name, "rsort" | "arsort");
        let keyed = !matches!(name, "sort" | "rsort" | "usort");
        let entries = values(&source)?;
        let mut order = stable_indices(entries.len(), |a,b| {
            self.work = self.work.checked_sub(1).ok_or("array sort work limit")?;
            let left = if name == "uksort" { &entries[a].0 } else { &entries[a].1 };
            let right = if name == "uksort" { &entries[b].0 } else { &entries[b].1 };
            let left = self.dynamic_return(left.share())?;
            let right = self.dynamic_return(right.share())?;
            let order = if let Some(callback) = callback {
                let value = self.invoke(callback, vec![left, right])?;
                let cast = self.cast_value(frame, "int", value)?;
                let V::Int(result) = cast else { return Err("sort callback result".into()) };
                result.cmp(&0)
            } else {
                self.sort_order(frame, mode, left, right)?
            };
            Ok(if descending { order.reverse() } else { order })
        })?;
        let mut result = self.array();
        for index in order.drain(..) {
            let (key_value, value) = &entries[index];
            if keyed {
                result.set(key(key_value)?, value.share()).map_err(|_| "sort keys limit")?;
            } else {
                result.append(value.share()).map_err(|_| "sort values limit")?;
            }
        }
        if let V::Reference(cell) = binding {
            self.assign_tracked_reference(cell, &V::Array(result))?;
        }
        Ok(V::Bool(true))
    }

    pub(super) fn sort_order(&mut self, frame: &Frame, mode: i64, left: V, right: V) -> R<Ordering> {
        if mode == 1 {
            let left = self.cast_value(frame, "float", left)?;
            let right = self.cast_value(frame, "float", right)?;
            let (V::Float(left),V::Float(right)) = (left,right) else { return Err("numeric sort conversion".into()) };
            return Ok(left.partial_cmp(&right).unwrap_or(Ordering::Equal));
        }
        if mode != 0 {
            let left = self.cast_value(frame, "string", left)?;
            let right = self.cast_value(frame, "string", right)?;
            let (V::Bytes(left),V::Bytes(right)) = (left,right) else { return Err("string sort conversion".into()) };
            let mut left = left.as_bytes().to_vec();
            let mut right = right.as_bytes().to_vec();
            if mode & 8 != 0 {
                left.make_ascii_lowercase();
                right.make_ascii_lowercase();
            }
            return Ok(if mode & 7 == 6 { super::expr::natural_order(&left,&right) } else { left.cmp(&right) });
        }
        let order = if matches!(left, V::Object(_)) || matches!(right, V::Object(_)) {
            self.compare_unit_objects(frame, "<=>", left, right)?
        } else {
            super::expr::binary("<=>", &left, &right)?
        };
        let V::Int(order) = order else { return Err("sort comparator result".into()) };
        Ok(order.cmp(&0))
    }
}

pub(super) fn stable_indices(len: usize, mut compare: impl FnMut(usize, usize) -> R<Ordering>) -> R<Vec<usize>> {
    let mut indices = Vec::new();
    indices.try_reserve_exact(len).map_err(|_| "array sort allocation")?;
    indices.extend(0..len);
    // Stable insertion uses constant extra space for a small input. Larger
    // arrays use a stable merge with an explicitly bounded temporary buffer.
    if len <= 16 {
        for index in 1..len {
            let mut position = index;
            while position > 0 && compare(indices[position - 1], indices[position])? == Ordering::Greater {
                indices.swap(position - 1, position);
                position -= 1;
            }
        }
        return Ok(indices);
    }
    let mut merged = Vec::new();
    merged.try_reserve_exact(len).map_err(|_| "array sort merge allocation")?;
    let mut width = 1;
    while width < len {
        merged.clear();
        for block in indices.chunks(width * 2) {
            let (left, right) = block.split_at(width.min(block.len()));
            let mut a = 0;
            let mut b = 0;
            while a < left.len() && b < right.len() {
                if compare(left[a], right[b])? != Ordering::Greater {
                    merged.push(left[a]);
                    a += 1;
                } else {
                    merged.push(right[b]);
                    b += 1;
                }
            }
            merged.extend_from_slice(&left[a..]);
            merged.extend_from_slice(&right[b..]);
        }
        std::mem::swap(&mut indices, &mut merged);
        width *= 2;
    }
    Ok(indices)
}
