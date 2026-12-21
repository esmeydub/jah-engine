//! Resolve abstract trait requirements against the class that consumes them.
//! Work with signatures, never with bodies or argument values.
use super::*;

fn head<'s, 'a>(ts: &'s [Token<'a>], at: usize) -> Result<&'s [Token<'a>]> {
    let end = (at + 2..ts.len())
        .find(|&i| matches!(ts[i].k, Lb | Semi))
        .ok_or_else(fail)?;
    Ok(&ts[first(ts, at)..end])
}

fn compatible(required: &[Token<'_>], implementation: &[Token<'_>]) -> bool {
    let Some(r) = required.iter().position(|t| t.k == Function) else {
        return false;
    };
    let Some(i) = implementation.iter().position(|t| t.k == Function) else {
        return false;
    };
    let has_static = |s: &[Token<'_>]| s.iter().any(|t| t.k == Static);
    // A trait requirement does not impose visibility. Staticness, argument
    // forms and existing return annotations must still agree. An implementation
    // may specify a return type where the requirement had none.
    let a = &required[r + 2..];
    let b = &implementation[i + 2..];
    has_static(&required[..r]) == has_static(&implementation[..i])
        && (a.len() == b.len()
            || (a.last().is_some_and(|t| t.k == Rp) && token(b, a.len()) == Colon))
        && a.iter()
            .zip(b)
            .all(|(x, y)| x.k == y.k || matches!((x.k, y.k), (Var(_), Var(_))))
}

pub(super) fn verify_class_method(
    ts: &[Token<'_>],
    map: &[usize],
    d: &Decl<'_>,
    req: usize,
    method: &[u8],
) -> Result<()> {
    let mut i = d.open + 1;
    while i < d.end {
        if ts[i].k == Function && word(token(ts, i + 1), method) {
            return compatible(head(ts, req)?, head(ts, i)?)
                .then_some(())
                .ok_or_else(fail);
        }
        i = if ts[i].k == Lb { map[i] + 1 } else { i + 1 };
    }
    Err(fail())
}

pub(super) fn resolve<'a>(
    ts: &[Token<'a>],
    defs: &[Decl<'a>],
    map: &[usize],
    d: &Decl<'a>,
    imports: &mut Vec<Token<'a>>,
) -> Result<()> {
    if !imports.iter().any(|t| t.k == Abstract) {
        return Ok(());
    }
    let local = pairs(imports)?;
    let mut remove = Vec::new();
    let mut index = 0;
    while index < imports.len() {
        if imports[index].k == Lb {
            index = local[index] + 1;
            continue;
        }
        if imports[index].k != Function
            || !imports[first(imports, index)..index]
                .iter()
                .any(|t| t.k == Abstract)
        {
            index += 1;
            continue;
        }
        let method = name(token(imports, index + 1))?;
        let req = head(imports, index)?;
        let begin = first(imports, index);
        let end = begin + req.len();
        if token(imports, end) != Semi {
            return Err(fail());
        }
        let find = |body: &[Token<'_>],
                    pairs: &[usize],
                    mut j: usize,
                    finish: usize,
                    inherited: bool|
         -> Result<Option<bool>> {
            while j < finish {
                if body[j].k == Function && word(token(body, j + 1), method) {
                    let mods = &body[first(body, j)..j];
                    if !mods
                        .iter()
                        .any(|t| t.k == Abstract || inherited && t.k == Private)
                    {
                        return Ok(Some(compatible(req, head(body, j)?)));
                    }
                }
                j = if body[j].k == Lb { pairs[j] + 1 } else { j + 1 };
            }
            Ok(None)
        };
        let mut matched = find(imports, &local, 0, imports.len(), false)?;
        let mut owner = d;
        for _ in 0..defs.len() {
            if matched.is_some() || token(ts, owner.start + 2) != Extends {
                break;
            }
            let Some(parent) = defs.iter().find(|p| {
                !p.is_trait && p.start < owner.start && word(token(ts, owner.start + 3), p.id)
            }) else {
                break;
            };
            matched = find(ts, map, parent.open + 1, parent.end, true)?;
            owner = parent;
        }
        match matched {
            Some(true) => add(&mut remove, (begin, end + 1), 64)?,
            Some(false) => return Err(fail()),
            None => (),
        }
        index = end + 1;
    }
    for (a, b) in remove.into_iter().rev() {
        imports.drain(a..b);
    }
    Ok(())
}
