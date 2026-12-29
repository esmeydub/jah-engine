//! Lower closed, public hooks into ordinary method bodies. Access from the
//! hook itself goes directly to its backing property. The generated names
//! are reserved only if this module contains hooks.
use super::variants::emit;
use super::*;
const GET: &[&[u8]] = &[
    b"jahGet0", b"jahGet1", b"jahGet2", b"jahGet3", b"jahGet4", b"jahGet5", b"jahGet6", b"jahGet7",
];
const SET: &[&[u8]] = &[
    b"jahSet0", b"jahSet1", b"jahSet2", b"jahSet3", b"jahSet4", b"jahSet5", b"jahSet6", b"jahSet7",
];
struct Hook<'a> {
    field: &'a [u8],
    read: bool,
    write: bool,
    backed: bool,
}
pub(super) fn lower<'a>(
    ts: Vec<Token<'a>>,
    names: &mut Vec<(&'static [u8], crate::ByteString)>,
    unit_dispatch: &mut bool,
) -> Result<Vec<Token<'a>>> {
    if !ts
        .windows(2)
        .any(|w| w[0].k == Lb && (word(w[1].k, b"get") || word(w[1].k, b"set")))
    {
        return Ok(ts);
    }
    let map = pairs(&ts)?;
    let defs = declarations(&ts, &map)?;
    let [d] = defs.as_slice() else { return Ok(ts) };
    if ts[d.start].k != Class
        || d.open != d.start + 2
        || ts
            .iter()
            .any(|t| GET.iter().chain(SET).any(|s| word(t.k, s)))
    {
        return Ok(ts);
    }
    let mut hooks = Vec::new();
    let mut class = Vec::new();
    let mut i = d.open + 1;
    while i < d.end {
        let start = i;
        let stop = (i..d.end)
            .find(|&j| matches!(ts[j].k, Lb | Semi))
            .ok_or_else(fail)?;
        i = if ts[stop].k == Lb {
            map[stop] + 1
        } else {
            stop + 1
        };
        if ts[stop].k != Lb || ts[start..stop].iter().any(|t| t.k == Function) {
            extend(&mut class, &ts[start..i])?;
            continue;
        }
        if ts[start].k != Public && !word(ts[start].k, b"var") {
            return Err(fail());
        }
        let var = (start + 1..stop)
            .find(|&j| matches!(ts[j].k, Var(_)))
            .ok_or_else(fail)?;
        let Var(field) = ts[var].k else {
            return Err(fail());
        };
        // Typed accessors require the original property contract at the call
        // boundary, including setter parameters and implicit getter returns.
        if var > start + 2 || hooks.len() >= GET.len() {
            return Err(fail());
        }
        *unit_dispatch |= var > start + 1;
        let mut h = Hook {
            field,
            read: false,
            write: false,
            backed: false,
        };
        let mut j = stop + 1;
        while j < i - 1 {
            let pos = ts[j].pos;
            let getter = word(ts[j].k, b"get");
            if getter {
                if h.read {
                    return Err(fail());
                }
                h.read = true;
            } else if word(ts[j].k, b"set") && !h.write {
                h.write = true
            } else {
                return Err(fail());
            }
            let method = if getter {
                GET[hooks.len()]
            } else {
                SET[hooks.len()]
            };
            let suffix: &[u8] = if getter { b"::get" } else { b"::set" };
            let label = crate::ByteString::from_slices(&[b"$", field, suffix], 8192, 8192)
                .map_err(|_| fail())?;
            add(names, (method, label), 2 * GET.len())?;
            emit(&mut class, pos, &[Public, Function, Name(method), Lp])?;
            j += 1;
            if !getter {
                if token(&ts, j) == Lp {
                    *unit_dispatch |= ts[j + 1..map[j]].iter().any(|token| token.k == Ls);
                    extend(&mut class, &ts[j + 1..map[j]])?;
                    j = map[j] + 1;
                } else {
                    extend(&mut class, &ts[start + 1..var])?;
                    emit(&mut class, pos, &[Var(b"value")])?;
                }
            }
            emit(&mut class, pos, &[Rp])?;
            if getter && var > start + 1 {
                emit(&mut class, pos, &[Colon])?;
                extend(&mut class, &ts[start + 1..var])?;
            }
            emit(&mut class, pos, &[Lb])?;
            let end = match token(&ts, j) {
                Arrow => {
                    if getter {
                        emit(&mut class, pos, &[Return])?
                    } else {
                        h.backed = true;
                        emit(
                            &mut class,
                            pos,
                            &[Var(b"this"), Member, Name(field), Assign],
                        )?
                    }
                    (j + 1..i - 1).find(|&a| ts[a].k == Semi).ok_or_else(fail)?
                }
                Lb => map[j],
                _ => return Err(fail()),
            };
            for a in j + 1..end {
                let t = ts[a];
                *unit_dispatch |= matches!(t.k, Function | Fn);
                *unit_dispatch |= t.k != Var(b"this") && token(&ts, a + 1) == Member
                    && token(&ts, a + 2) == Name(field);
                if t.k == Var(b"this")
                    && token(&ts, a + 1) == Member
                    && token(&ts, a + 2) == Name(field)
                {
                    h.backed = true;
                }
                if word(t.k, b"__PROPERTY__") {
                    emit(&mut class, t.pos, &[NameLiteral(field)])?
                } else if word(t.k, b"__METHOD__") || word(t.k, b"__FUNCTION__") {
                    emit(&mut class, t.pos, &[Lp])?;
                    if word(t.k, b"__METHOD__") {
                        emit(
                            &mut class,
                            t.pos,
                            &[NameLiteral(d.id), Dot, NameLiteral(b"::"), Dot],
                        )?
                    }
                    emit(
                        &mut class,
                        t.pos,
                        &[
                            NameLiteral(b"$"),
                            Dot,
                            NameLiteral(field),
                            Dot,
                            NameLiteral(if getter { b"::get" } else { b"::set" }),
                            Rp,
                        ],
                    )?;
                } else {
                    add(&mut class, t, MAX)?
                }
            }
            if ts[j].k == Arrow {
                emit(&mut class, pos, &[Semi])?
            }
            emit(&mut class, pos, &[Rb])?;
            j = end + 1;
        }
        if h.backed {
            emit(&mut class, ts[start].pos, &[Public])?;
            extend(&mut class, &ts[start + 1..stop])?;
            emit(&mut class, ts[start].pos, &[Semi])?;
        } else if stop != var + 1 {
            return Err(fail());
        }
        add(&mut hooks, h, GET.len())?;
    }
    if hooks.is_empty() {
        return Ok(ts);
    }
    let mut out = Vec::new();
    let mut i = 0;
    let mut close = None;
    while i < ts.len() {
        let t = ts[i];
        if i == d.open {
            add(&mut out, t, MAX)?;
            extend(&mut out, &class)?;
            i = d.end;
            continue;
        }
        if close == Some(i) {
            emit(&mut out, t.pos, &[Rp])?;
            close = None;
        }
        if t.k == Member && token(&ts, i + 2) != Lp {
            if let Some((n, h)) = hooks
                .iter()
                .enumerate()
                .find(|(_, h)| token(&ts, i + 1) == Name(h.field))
            {
                let write = token(&ts, i + 2) == Assign;
                if matches!(
                    token(&ts, i + 2),
                    Update(_) | Inc | Dec | CoalesceAssign | Ls
                ) {
                    return Err(fail());
                }
                if write && h.write {
                    if close.is_some()
                        || i < 1
                        || !matches!(ts[i - 1].k, Var(_))
                        || i > 1 && !matches!(ts[i - 2].k, Semi | Rb | Lb)
                    {
                        return Err(fail());
                    }
                    close = Some(
                        (i + 3..ts.len())
                            .find(|&j| ts[j].k == Semi)
                            .ok_or_else(fail)?,
                    );
                    emit(&mut out, t.pos, &[Member, Name(SET[n]), Lp])?;
                    i += 3;
                    continue;
                } else if !write && h.read {
                    emit(&mut out, t.pos, &[Member, Name(GET[n]), Lp, Rp])?;
                    i += 2;
                    continue;
                } else if !h.backed {
                    return Err(fail());
                }
            }
        }
        add(&mut out, t, MAX)?;
        i += 1;
    }
    Ok(out)
}
