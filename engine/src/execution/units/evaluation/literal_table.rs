//! Identify immutable array literals for PHP's collected-value count.
use super::super::{parts, s, Tokens};

pub(in crate::execution::units) fn entries_are_literal(tokens: &Tokens, depth: usize) -> bool {
    if depth >= crate::array::MAX_ARRAY_DEPTH {
        return false;
    }
    parts(tokens).all(|item| match item.iter().position(|token| token.s() == "=>") {
        Some(split) => is_literal(&item[..split], depth) && is_literal(&item[split + 1..], depth),
        None => is_literal(item, depth),
    })
}

fn is_literal(tokens: &Tokens, depth: usize) -> bool {
    match tokens {
        [value] if value.s() == "[" => entries_are_literal(value.body(), depth + 1),
        [array, group] if array.s().eq_ignore_ascii_case("array") && group.s() == "(" => {
            entries_are_literal(group.body(), depth + 1)
        }
        [value] => {
            let word = value.s();
            value.binary().is_some()
                || word.starts_with('\'')
                || word.strip_prefix('"').is_some_and(|body| !body.contains('$'))
                || matches!(word.to_ascii_lowercase().as_str(), "true" | "false" | "null")
                || word.as_bytes().first().is_some_and(u8::is_ascii_digit)
        }
        [sign, number] if matches!(sign.s(), "+" | "-") => {
            s(tokens, 1).as_bytes().first().is_some_and(u8::is_ascii_digit)
                && number.body().is_empty()
        }
        _ => false,
    }
}
