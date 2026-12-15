//! Validate declaration-only PHP contracts before dispatch support is checked.
//! An inconclusive scan leaves the normal parser and its restrictions in charge.
use super::super::{parameters, DeclarationDiagnostic};
use super::{plan_error, CompileError, Token, K, MAX_ARGS};

struct Contract {
    params: Option<&'static [&'static [u8]]>,
    result: Option<&'static [u8]>,
    is_static: bool,
}

fn contract(method: &[u8]) -> Option<Contract> {
    const RULES: &[(&[u8], Option<&[&[u8]]>, Option<&[u8]>, bool)] = &[
        (b"__construct", None, Some(b""), false),
        (b"__destruct", Some(&[]), Some(b""), false),
        (b"__invoke", None, None, false),
        (b"__clone", Some(&[]), Some(b"void"), false),
        (b"__get", Some(&[b"string"]), None, false),
        (b"__set", Some(&[b"string", b""]), Some(b"void"), false),
        (b"__isset", Some(&[b"string"]), Some(b"bool"), false),
        (b"__unset", Some(&[b"string"]), Some(b"void"), false),
        (b"__call", Some(&[b"string", b"array"]), None, false),
        (b"__callStatic", Some(&[b"string", b"array"]), None, true),
        (b"__toString", Some(&[]), Some(b"string"), false),
        (b"__debugInfo", Some(&[]), Some(b"?array"), false),
        (b"__serialize", Some(&[]), Some(b"array"), false),
        (b"__unserialize", Some(&[b"array"]), Some(b"void"), false),
        (b"__sleep", Some(&[]), Some(b"array"), false),
        (b"__wakeup", Some(&[]), Some(b"void"), false),
        (b"__set_state", Some(&[b"array"]), Some(b"object"), true),
    ];
    let &(_, params, result, is_static) =
        RULES.iter().find(|r| method.eq_ignore_ascii_case(r.0))?;
    Some(Contract {
        params,
        result,
        is_static,
    })
}

// Arguments are contravariant, results covariant. Qualified names have
// already been resolved by the namespace pass. Defer complex types.
fn compatible(ts: &[Token<'_>], expected: &[u8], result: bool) -> Option<bool> {
    if ts.is_empty() || expected.is_empty() {
        return Some(true);
    }
    let nullable = ts[0].k == K::Question;
    let atoms = &ts[usize::from(nullable)..];
    if atoms.len() % 2 == 0 || nullable && atoms.len() != 1 {
        return None;
    }
    let mut ok = result && (!nullable || expected == b"?array");
    for (i, t) in atoms.iter().enumerate() {
        if i % 2 == 1 {
            if t.k != K::BitOr {
                return None;
            }
            continue;
        }
        let name: &[u8] = match t.k {
            K::Array => b"array",
            K::Null => b"null",
            K::True => b"true",
            K::False => b"false",
            K::Static => b"static",
            K::Name(n) => n,
            _ => return None,
        };
        let is = |s: &[u8]| name.eq_ignore_ascii_case(s);
        if result {
            ok &= is(expected)
                || is(b"never")
                || (expected == b"?array" && (is(b"array") || is(b"null")))
                || (expected == b"bool" && (is(b"false") || is(b"true")))
                || (expected == b"object"
                    && (!super::super::namespaces::builtin_type(name)
                        || is(b"self")
                        || is(b"static")
                        || is(b"parent")));
        } else {
            ok |= is(expected) || is(b"mixed") || (expected == b"array" && is(b"iterable"));
        }
    }
    Some(ok)
}

pub(super) fn violation(
    ts: &[Token<'_>],
    i: usize,
    class: &[u8],
    method: &[u8],
    is_static: bool,
    diagnostic: &mut Option<DeclarationDiagnostic>,
) -> Option<CompileError> {
    let rule = contract(method)?;
    if ts.get(i + 2)?.k != K::Lp {
        return None;
    }
    let pos = ts[i].pos;
    let mut at = i + 3;
    let mut count = 0;
    let mut by_ref = false;
    let mut bad_param = None;
    while ts.get(at)?.k != K::Rp {
        if count >= MAX_ARGS {
            return None;
        }
        let start = at;
        at = parameters::scan_prefix(ts, at).unwrap_or(at);
        let ty = &ts[start..at];
        let reference = ts.get(at)?.k == K::Amp;
        at += usize::from(reference);
        let rest = ts.get(at)?.k == K::Ellipsis;
        at += usize::from(rest);
        let K::Var(var) = ts.get(at)?.k else {
            return None;
        };
        at += 1;
        if !rest {
            by_ref |= reference;
            if let Some(expected) = rule.params.and_then(|p| p.get(count)) {
                if bad_param.is_none() && !compatible(ty, expected, false)? {
                    bad_param = Some((count, var, *expected));
                }
            }
            count += 1;
        }
        if ts.get(at)?.k == K::Assign {
            if !matches!(
                ts.get(at + 1)?.k,
                K::Num(_) | K::Str(..) | K::True | K::False | K::Null
            ) {
                return None;
            }
            at += 2;
        }
        if ts.get(at)?.k == K::Comma {
            at += 1;
        } else if ts.get(at)?.k != K::Rp {
            return None;
        }
        if rest && ts.get(at)?.k != K::Rp {
            return None;
        }
    }
    at += 1;
    let ret = if ts.get(at)?.k == K::Colon {
        at += 1;
        let start = at;
        while !matches!(ts.get(at)?.k, K::Lb | K::Semi) {
            if at - start >= 256 || matches!(ts[at].k, K::Eof | K::Rb) {
                return None;
            }
            at += 1;
        }
        if at == start {
            return None;
        }
        Some(&ts[start..at])
    } else {
        None
    };
    if !matches!(ts.get(at)?.k, K::Lb | K::Semi) {
        return None;
    }
    let mut error = |msg: &[u8]| {
        plan_error(
            pos,
            true,
            diagnostic,
            &[b"Method ", class, b"::", method, b"() ", msg],
        )
    };
    if let Some(params) = rule.params {
        if count != params.len() {
            return Some(error(match params.len() {
                0 => b"cannot take arguments",
                1 => b"must take exactly 1 argument",
                _ => b"must take exactly 2 arguments",
            }));
        }
        if by_ref {
            return Some(error(b"cannot take arguments by reference"));
        }
    }
    if rule.is_static != is_static {
        return Some(error(if is_static {
            b"cannot be static"
        } else {
            b"must be static"
        }));
    }
    if ret.is_some() && rule.result == Some(b"") {
        return Some(error(b"cannot declare a return type"));
    }
    if let Some((n, var, expected)) = bad_param {
        return Some(plan_error(
            pos,
            true,
            diagnostic,
            &[
                class,
                b"::",
                method,
                b"(): Parameter #",
                if n == 0 { b"1" } else { b"2" },
                b" ($",
                var,
                b") must be of type ",
                expected,
                b" when declared",
            ],
        ));
    }
    let expected = rule.result?;
    if !compatible(ret?, expected, true)? {
        return Some(plan_error(
            pos,
            true,
            diagnostic,
            &[
                class,
                b"::",
                method,
                b"(): Return type must be ",
                expected,
                b" when declared",
            ],
        ));
    }
    None
}
