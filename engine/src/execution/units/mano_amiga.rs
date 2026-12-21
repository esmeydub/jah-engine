//! Syntax only. No values, references, receivers, class lookups or effects
//! escape the evaluation where they belong.
use super::Tokens;

pub(super) fn rank(op: &str) -> usize {
    match op {
        "=" | "??=" | ".=" | "+=" | "-=" => 1,
        "?" => 2,
        "??" => 3,
        "||" | "or" => 4,
        "&&" | "and" => 5,
        "|" => 6,
        "&" => 7,
        "===" | "!==" | "==" | "!=" => 8,
        "<" | ">" | "<=" | ">=" => 9,
        "." => 10,
        "<<" | ">>" => 11,
        "+" | "-" => 12,
        "*" | "/" | "%" => 13,
        "instanceof" => 14,
        _ => 99,
    }
}

// A token belongs to one immutable sequence. Its offset plus the length
// identifies a slice, including subexpressions that share the same head.
// Copies into synthetic code discard the hint. Store the longest prefix
// so descending into a left operand cannot evict the outer plan.
pub(super) fn operator(tokens: &Tokens) -> Option<usize> {
    let first = tokens.first()?;
    if tokens.len() == 1 {
        return (first.s() == "xor").then_some(0);
    }
    let (len, encoded) = first.plan.get();
    if usize::from(len) == tokens.len() {
        return usize::from(encoded).checked_sub(1);
    }
    let split = prepare(tokens);
    if let Ok(width) = u16::try_from(tokens.len()) {
        if width > len {
            // Zero denotes an expression without a binary operator.
            first.plan.set((width, split.map_or(0, |i| (i + 1) as u16)));
        }
    }
    split
}
fn prepare(t: &Tokens) -> Option<usize> {
    // xor binds last even when a lower-level scan stops early at '='.
    if let Some(i) = t.iter().position(|x| x.s() == "xor") {
        return Some(i);
    }
    let mut split = None;
    let mut min = 99;
    for (i, x) in t.iter().enumerate().skip(1) {
        let p = rank(x.s());
        if p == 99 {
            continue;
        }
        if (p == 1 && min <= 5) || (p == 1 && min == 8) {
            break;
        }
        if p < min || p == min && p > 3 {
            split = Some(i);
            min = p;
        }
        if p == 1 || p == 2 {
            break;
        }
    }
    split
}
