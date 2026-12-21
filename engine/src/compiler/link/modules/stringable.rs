//! String contexts with a statically known receiver. Dispatch and return
//! validation use ordinary methods, including inherited overrides.
use super::*;

pub(super) fn lower<'a>(
    ts: &[Token<'a>],
    map: &[usize],
    defs: &[Decl<'a>],
) -> Result<Vec<Token<'a>>> {
    let mut out = Vec::new();
    // Record the owner, not just the fact that some class is stringable.
    let mut receivers: Vec<(&[u8], usize)> = Vec::new();
    let mut stringable = [false; 64];
    let mut fields = Vec::new();
    for (index, d) in defs.iter().enumerate() {
        if token(ts, d.start + 2) == Extends {
            if let Some(parent) = defs[..index]
                .iter()
                .position(|base| word(token(ts, d.start + 3), base.id))
            {
                stringable[index] = stringable[parent];
            }
        }
        let mut j = d.open + 1;
        while j < d.end {
            if ts[j].k == Function && word(token(ts, j + 1), b"__toString") {
                stringable[index] = true;
            }
            if ts[j].k == Public && word(token(ts, j + 1), b"string") {
                if let Var(field) = token(ts, j + 2) {
                    add(&mut fields, (index, field), CAP)?;
                }
            }
            j = if ts[j].k == Lb { map[j] + 1 } else { j + 1 };
        }
    }
    let strict = ts
        .windows(3)
        .any(|w| word(w[0].k, b"strict_types") && w[1].k == Assign && w[2].k == Num(b"1"));
    let owner = |k| defs.iter().position(|d| word(k, d.id));
    let mut i = 0;
    while i < ts.len() {
        let t = ts[i];
        let pos = t.pos;
        if let Some(d) = defs.iter().find(|d| d.start == i) {
            let mut j = i;
            while j <= d.end {
                add(&mut out, ts[j], MAX)?;
                // PHP imposes the string return contract even if absent.
                if j >= i + 3
                    && ts[j - 3].k == Function
                    && word(ts[j - 2].k, b"__toString")
                    && ts[j - 1].k == Lp
                    && ts[j].k == Rp
                    && token(ts, j + 1) == Lb
                {
                    for k in [Colon, Name(b"string")] {
                        add(&mut out, Token { k, pos: ts[j].pos }, MAX)?;
                    }
                }
                j += 1;
            }
            i = d.end + 1;
            continue;
        }
        if t.k == Function {
            let open = (i..ts.len()).find(|&j| ts[j].k == Lb).ok_or_else(fail)?;
            extend(&mut out, &ts[i..=map[open]])?;
            i = map[open] + 1;
            continue;
        }
        if let Var(v) = t.k {
            if token(ts, i + 1) == Assign {
                receivers.retain(|(id, _)| *id != v);
                if token(ts, i + 2) == New {
                    if let Some(class) = owner(token(ts, i + 3)) {
                        add(&mut receivers, (v, class), CAP)?;
                    }
                }
            }
        }
        let prev = if i > 0 { ts[i - 1].k } else { Eof };
        let known = |v: &[u8]| receivers.iter().find(|(id, _)| *id == v).map(|(_, n)| *n);
        let (end, class) = match t.k {
            Var(v) => (i + 1, known(v)),
            New => (
                if token(ts, i + 2) == Lp {
                    map[i + 2] + 1
                } else {
                    i + 2
                },
                owner(token(ts, i + 1)),
            ),
            Interpolated(raw, ..)
                if raw.starts_with(b"$") && known(&raw[1..]).is_some_and(|n| stringable[n]) =>
            {
                for k in [Var(&raw[1..]), Member, Name(b"__toString"), Lp, Rp] {
                    add(&mut out, Token { k, pos }, MAX)?;
                }
                i += 1;
                continue;
            }
            _ => (i + 1, None),
        };
        if class.is_some_and(|n| stringable[n])
            && !matches!(token(ts, end), Member | NullsafeMember | Ls | Scope | Lp)
        {
            let (mut left, mut right) = (i, end);
            while left > 0 && ts[left - 1].k == Lp && map[left - 1] == right {
                if left >= 2 && matches!(ts[left - 2].k, Name(_) | Var(_) | Rp | Rs) {
                    break;
                }
                left -= 1;
                right += 1;
            }
            let context = if left > 0 { ts[left - 1].k } else { Eof };
            let property = !strict
                && prev == Assign
                && i >= 4
                && ts[i - 3].k == Member
                && matches!((ts[i-4].k,ts[i-2].k),(Var(obj),Name(field)) if known(obj).is_some_and(|n|fields.contains(&(n,field))));
            let builtin = !strict
                && left >= 2
                && context == Lp
                && token(ts, right) == Rp
                && [
                    b"strtoupper".as_slice(),
                    b"strtolower",
                    b"strval",
                    b"strlen",
                ]
                .iter()
                .any(|key| word(ts[left - 2].k, key));
            if matches!(
                context,
                Dot | Echo | Print | Cast(crate::execution::CastKind::String)
            ) || token(ts, right) == Dot
                || property
                || builtin
            {
                add(&mut out, Token { k: Lp, pos }, MAX)?;
                extend(&mut out, &ts[i..end])?;
                for k in [Rp, Member, Name(b"__toString"), Lp, Rp] {
                    add(&mut out, Token { k, pos }, MAX)?;
                }
                i = end;
                continue;
            }
        }
        if let Var(v) = t.k {
            if matches!(token(ts, i + 1), Update(_) | Inc | Dec)
                || matches!(prev, Amp | As | Inc | Dec)
            {
                receivers.retain(|(id, _)| *id != v);
            }
        }
        add(&mut out, t, MAX)?;
        i += 1;
    }
    Ok(out)
}
