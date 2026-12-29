//! Uniqueness keeps the first surviving entry and its original key and alias.
use super::*;
use std::cmp::Ordering;

impl Request {
    pub(super) fn unique_array(&mut self, frame: &Frame, value: &V, flags: Option<&V>) -> R<V> {
        if !matches!(value, V::Array(_)) {
            let actual = self.value_type(value)?;
            return self.native_exception("TypeError",
                format!("array_unique(): Argument #1 ($array) must be of type array, {actual} given"));
        }
        let flags = match flags {
            None => 2,
            Some(V::Int(mode)) => *mode,
            Some(value) => {
                let contract = call_types::Contract { groups: vec![vec!["int".into()]] };
                let value = self.dynamic_return(value.share())?;
                let result = self.coerce_call_value(&frame.ctx, &contract, &value, self.call_trace.site_strict())?;
                let Some(V::Int(mode)) = result else {
                    let actual = self.call_diagnostic_type(&value)?;
                    return self.native_exception("TypeError",
                        format!("array_unique(): Argument #2 ($flags) must be of type int, {actual} given"));
                };
                mode
            }
        };
        let flags = match flags {
            1 | 2 | 5 | 6 | 10 | 14 => flags,
            _ => 0,
        };
        let entries = values(value)?;
        self.work = self.work.checked_sub(entries.len()).ok_or("array_unique work limit")?;
        let mut duplicates = vec![false; entries.len()];
        if flags == 2 {
            let mut seen = HashSet::new();
            for (index, (_, value)) in entries.iter().enumerate() {
                let value = self.dynamic_return(value.share())?;
                let V::Bytes(value) = self.cast_value(frame, "string", value)? else {
                    return Err("array_unique string conversion".into());
                };
                duplicates[index] = !seen.insert(value.as_bytes().to_vec());
            }
        } else {
            let mut enums = HashSet::new();
            let mut comparable = Vec::new();
            for (index, (_, value)) in entries.iter().enumerate() {
                let value = self.dynamic_return(value.share())?;
                match value {
                    V::Object(id) if flags == 0 && self.enum_object(id) => {
                        duplicates[index] = !enums.insert(id);
                    }
                    value => comparable.push((index, value)),
                }
            }
            let order = array_sort::stable_indices(comparable.len(), |left, right| {
                self.compare_unique(frame, flags, &comparable[left].1, &comparable[right].1)
            })?;
            if let Some((&first, rest)) = order.split_first() {
                let mut kept = first;
                for &position in rest {
                    if self.compare_unique(frame, flags, &comparable[kept].1, &comparable[position].1)? == Ordering::Equal {
                        let discarded = if comparable[kept].0 <= comparable[position].0 {
                            position
                        } else {
                            std::mem::replace(&mut kept, position)
                        };
                        duplicates[comparable[discarded].0] = true;
                    } else {
                        kept = position;
                    }
                }
            }
        }
        let mut output = self.array();
        for ((name, value), duplicate) in entries.into_iter().zip(duplicates) {
            if !duplicate {
                output.set(key(&name)?, value).map_err(|_| "array_unique result")?;
            }
        }
        Ok(V::Array(output))
    }

    fn compare_unique(&mut self, frame: &Frame, mode: i64, left: &V, right: &V) -> R<Ordering> {
        self.work = self.work.checked_sub(1).ok_or("array_unique comparisons")?;
        if mode == 5 {
            let V::Bytes(left) = self.cast_value(frame, "string", left.share())? else {
                return Err("array_unique locale comparison".into());
            };
            let V::Bytes(right) = self.cast_value(frame, "string", right.share())? else {
                return Err("array_unique locale comparison".into());
            };
            return Ok(left.as_bytes().cmp(right.as_bytes()));
        }
        self.sort_order(frame, mode, left.share(), right.share())
    }
}
