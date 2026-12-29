//! Syntax only. No values, references, receivers, class lookups or effects
//! escape the evaluation where they belong.
use super::Tokens;

pub(super) fn rank(op: &str) -> usize {
    match op {
        "=" | "??=" | ".=" | "+=" | "-=" | "*=" | "/=" | "%=" | "**=" | "<<=" | ">>=" | "&=" | "|=" | "^=" => 1,
        "?" => 2,
        "??" => 3,
        "||" | "or" => 4,
        "&&" | "and" => 5,
        "|" => 6,
        "^" => 7,
        "&" => 8,
        "===" | "!==" | "==" | "!=" | "<>" | "<=>" => 9,
        "<" | ">" | "<=" | ">=" => 10,
        "." => 11,
        "<<" | ">>" => 12,
        "+" | "-" => 13,
        "*" | "/" | "%" => 14,
        "instanceof" => 15,
        "**" => 16,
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
    let plan = first.plan.get();
    if let Some(index) = plan.operator(tokens.len()) {
        return index;
    }
    let split = prepare(tokens);
    first.plan.set(plan.with_operator(tokens.len(), split));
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
        if (p == 1 && min <= 5) || (p == 1 && min == 9) {
            break;
        }
        if matches!(x.s(), "+" | "-") && rank(t[i - 1].s()) != 99 {
            continue;
        }
        if p < min || p == min && p > 3 && x.s() != "**" {
            split = Some(i);
            min = p;
        }
        if p == 1 || p == 2 {
            break;
        }
    }
    split
}
