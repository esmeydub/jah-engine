//! Compare PHP version components without relying on host integer widths.
use super::*;
use std::cmp::Ordering;

fn parts_version(version: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut tail = version;
    std::iter::from_fn(move || {
        let start = tail.iter().position(u8::is_ascii_alphanumeric)?;
        tail = &tail[start..];
        let number = tail[0].is_ascii_digit();
        let end = tail.iter().position(|byte| !byte.is_ascii_alphanumeric() || byte.is_ascii_digit() != number)
            .unwrap_or(tail.len());
        let (part, rest) = tail.split_at(end);
        tail = rest;
        Some(part)
    })
}

fn stage(label: &[u8]) -> i8 {
    match label {
        b"dev" => 0,
        b"a" | b"alpha" => 1,
        b"b" | b"beta" => 2,
        b"RC" | b"rc" => 3,
        b"p" | b"pl" => 5,
        _ => -1,
    }
}

fn numeric(part: &[u8]) -> Option<&[u8]> {
    if !part.first()?.is_ascii_digit() {
        return None;
    }
    let leading_zeroes = part.iter().take_while(|&&digit| digit == b'0').count();
    Some(&part[leading_zeroes..])
}

fn compare_versions(left: &[u8], right: &[u8]) -> Ordering {
    if left.is_empty() || right.is_empty() {
        return left.is_empty().cmp(&right.is_empty()).reverse();
    }
    let (mut left, mut right) = (parts_version(left), parts_version(right));
    loop {
        let (left, right) = (left.next(), right.next());
        let comparison = match (left, right) {
            (None, None) => return Ordering::Equal,
            (Some(part), None) if numeric(part).is_some() => return Ordering::Greater,
            (None, Some(part)) if numeric(part).is_some() => return Ordering::Less,
            (Some(part), None) => stage(part).cmp(&4),
            (None, Some(part)) => 4.cmp(&stage(part)),
            (Some(left), Some(right)) => match (numeric(left), numeric(right)) {
                (Some(left), Some(right)) => left.len().cmp(&right.len()).then_with(|| left.cmp(right)),
                (Some(_), None) => 4.cmp(&stage(right)),
                (None, Some(_)) => stage(left).cmp(&4),
                (None, None) => stage(left).cmp(&stage(right)),
            },
        };
        if !comparison.is_eq() {
            return comparison;
        }
    }
}

impl Request {
    pub(super) fn compare_version_arguments(&mut self, frame: &Frame, args: &[V], line: Option<u32>) -> R<V> {
        let [left, right, remaining @ ..] = args else {
            return self.native_exception("ArgumentCountError", format!("version_compare() expects at least 2 arguments, {} given", args.len()));
        };
        if remaining.len() > 1 {
            return self.native_exception("ArgumentCountError", format!("version_compare() expects at most 3 arguments, {} given", args.len()));
        }
        let left = self.native_string_argument(frame, "version_compare", "version1", left, line)?;
        let right = match right {
            V::Bytes(bytes) => bytes.share(),
            _ => {
                let kind = self.value_type(right)?;
                if self.call_trace.scope_strict(&frame.ctx) || matches!(right, V::Array(_)) {
                    return self.native_exception("TypeError", format!(
                        "version_compare(): Argument #2 ($version2) must be of type string, {kind} given"
                    ));
                }
                let V::Bytes(text) = self.cast_value(frame, "string", right.share())? else {
                    return Err("version string conversion".into());
                };
                text
            }
        };
        self.work = self.work.checked_sub(left.as_bytes().len().saturating_add(right.as_bytes().len())).ok_or("version comparison work limit")?;
        let comparison = compare_versions(left.as_bytes(), right.as_bytes());
        let Some(operator) = remaining.first().filter(|value| !matches!(value, V::Null)) else {
            return Ok(V::Int(match comparison { Ordering::Less => -1, Ordering::Equal => 0, Ordering::Greater => 1 }));
        };
        let result = match string(operator)?.as_str() {
            "<" | "lt" => comparison.is_lt(),
            "<=" | "le" => comparison.is_le(),
            ">" | "gt" => comparison.is_gt(),
            ">=" | "ge" => comparison.is_ge(),
            "=" | "==" | "eq" => comparison.is_eq(),
            "!=" | "<>" | "ne" => comparison.is_ne(),
            _ => return self.native_exception("ValueError",
                "version_compare(): Argument #3 ($operator) must be a valid comparison operator".into()),
        };
        Ok(V::Bool(result))
    }
}
