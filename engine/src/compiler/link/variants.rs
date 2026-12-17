//! Enum lowering shares the request's singleton slots across lexical frames.
//! These synthetic names contain NUL and cannot collide with PHP variables.
use super::*;
pub(super) fn bind<'a>(ts: Vec<Token<'a>>) -> Result<Vec<Token<'a>>> {
    let map = pairs(&ts)?;
    let mut out = Vec::new();
    let mut open = None;
    for (i, t) in ts.iter().enumerate() {
        if t.k == Function {
            open = (i + 1..ts.len())
                .find(|&a| matches!(ts[a].k, Lb | Semi))
                .filter(|&a| ts[a].k == Lb);
        }
        add(&mut out, *t, MAX)?;
        if open == Some(i) {
            let mut seen = [false; 128];
            for x in &ts[i + 1..map[i]] {
                if let Var(n) = x.k {
                    if n.is_empty() || n.len() > 128 || n[0] != 0 || seen[n.len() - 1] {
                        continue;
                    }
                    seen[n.len() - 1] = true;
                    for k in [Name(b"global"), Var(n), Semi] {
                        add(&mut out, Token { k, pos: t.pos }, MAX)?;
                    }
                }
            }
            open = None;
        }
    }
    Ok(out)
}
pub(super) fn integer<'a>(ts: &[Token<'a>], i: usize, source: &'a [u8]) -> Option<K<'a>> {
    if token(ts, i) != Sub {
        return None;
    }
    let Num(n) = token(ts, i + 1) else {
        return None;
    };
    if !n.iter().all(u8::is_ascii_digit) || n.starts_with(b"0") {
        return None;
    }
    let text = source.get(ts[i].pos..ts[i + 1].pos.checked_add(n.len())?)?;
    if text.get(1..) != Some(n) {
        return None;
    }
    Some(Num(text))
}
pub(super) fn emit<'a>(out: &mut Vec<Token<'a>>, pos: usize, ks: &[K<'a>]) -> Result<()> {
    for &k in ks {
        add(out, Token { k, pos }, MAX)?
    }
    Ok(())
}
pub(super) fn exception<'a>(
    out: &mut Vec<Token<'a>>,
    pos: usize,
    kind: &'static [u8],
    parts: &[K<'a>],
) -> Result<()> {
    emit(out, pos, &[Lp, Throw, New, Name(kind), Lp])?;
    for (i, &k) in parts.iter().enumerate() {
        if i > 0 {
            emit(out, pos, &[Dot])?
        }
        emit(out, pos, &[k])?
    }
    emit(out, pos, &[Rp, Rp])
}
pub(super) fn decode<'a>(data: &[u8], cases: &[Variant<'a>]) -> Result<K<'a>> {
    let raw = data.strip_prefix(b"E:").ok_or_else(fail)?;
    let i = raw.iter().position(|&c| c == b':').ok_or_else(fail)?;
    let len = std::str::from_utf8(&raw[..i])
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .ok_or_else(fail)?;
    let body = raw[i + 1..]
        .strip_prefix(b"\"")
        .and_then(|s| s.strip_suffix(b"\";"))
        .ok_or_else(fail)?;
    if len != body.len() {
        return Err(fail());
    }
    let colon = body.iter().position(|&c| c == b':').ok_or_else(fail)?;
    cases
        .iter()
        .find(|c| c.owner.eq_ignore_ascii_case(&body[..colon]) && c.name == &body[colon + 1..])
        .map(|c| c.slot)
        .ok_or_else(fail)
}
