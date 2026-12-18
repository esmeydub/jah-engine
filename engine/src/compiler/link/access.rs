//! Closed single-class overloaded access. Snapshot the receiver and key
//! in the method frame before asking user code whether the value exists.
use super::*;

pub(super) fn lower<'a>(ts: &[Token<'a>]) -> Result<Option<Vec<Token<'a>>>> {
    let map = pairs(ts)?;
    let defs = declarations(ts, &map)?;
    let [d] = defs.as_slice() else {
        return Ok(None);
    };
    if ts[d.start].k != Class
        || ts.iter().any(|t| {
            matches!(t.k, Namespace | Extends)
                || word(t.k, b"jahReadPresent")
                || word(t.k, b"jahStoreValue")
        })
    {
        return Ok(None);
    }
    let offsets = token(ts, d.start + 2) == Implements
        && word(token(ts, d.open - 1), b"ArrayAccess")
        && d.open == d.start + 4;
    if !offsets && d.open != d.start + 2 {
        return Ok(None);
    }
    let [get, set, check, remove]: [&[u8]; 4] = if offsets {
        [b"offsetGet", b"offsetSet", b"offsetExists", b"offsetUnset"]
    } else {
        [b"__get", b"__set", b"__isset", b"__unset"]
    };
    let has = |id: &[u8]| {
        ts[d.open..d.end]
            .windows(2)
            .any(|w| w[0].k == Function && word(w[1].k, id))
    };
    if offsets && ![get, set, check, remove].iter().all(|k| has(k)) {
        return Ok(None);
    }
    if !offsets {
        // Dynamic names might resolve to visible declared properties.
        let mut j = d.open + 1;
        while j < d.end {
            if matches!(ts[j].k, Var(_) | Private | Protected | Static) {
                return Ok(None);
            }
            if ts[j].k == Function {
                j = (j + 1..d.end).find(|&q| ts[q].k == Lb).ok_or_else(fail)?;
                j = map[j];
            }
            j += 1;
        }
    }
    let mut out = Vec::new();
    let mut objects = Vec::new();
    let mut read = false;
    let mut write = false;
    let mut used = false;
    let mut i = d.end + 1;
    while i < ts.len() {
        let t = ts[i];
        let pos = t.pos;
        let wrapped = matches!(t.k, Empty | Isset | Unset) && token(ts, i + 1) == Lp;
        let start = if wrapped { i + 2 } else { i };
        let receiver = token(ts, start);
        if let Var(v) = receiver {
            if token(ts, start + 1) == Assign {
                objects.retain(|x| *x != v);
                if token(ts, start + 2) == New && word(token(ts, start + 3), d.id) {
                    add(&mut objects, v, 64)?
                }
            }
            let op = token(ts, start + 1);
            if objects.contains(&v) && (offsets && op == Ls || !offsets && op == Member) {
                let (end, key) = if offsets {
                    let end = map[start + 1];
                    if end != start + 3 {
                        return Ok(None);
                    }
                    (end + 1, ts[start + 2].k)
                } else {
                    let key = match token(ts, start + 2) {
                        Var(n) => Var(n),
                        Name(n) => NameLiteral(n),
                        _ => return Ok(None),
                    };
                    (start + 3, key)
                };
                if !offsets && token(ts, end) == Lp {
                    add(&mut out, t, MAX)?;
                    i += 1;
                    continue;
                }
                if !matches!(key, Var(_) | Str(..) | Num(_) | NameLiteral(_)) {
                    return Ok(None);
                }
                if wrapped && token(ts, end) != Rp {
                    return Ok(None);
                }
                let mut emit = |ks: &[K<'a>]| -> Result<()> {
                    for &k in ks {
                        add(&mut out, Token { k, pos }, MAX)?
                    }
                    Ok(())
                };
                // Object property names are strings. ArrayAccess retains
                // the supplied offset type, including integers.
                let stringify = !offsets && matches!(key, Var(_));
                let next = token(ts, end);
                let method = if wrapped && t.k == Isset && has(check) {
                    emit(&[Not, Not])?;
                    check
                } else if wrapped && t.k == Unset && has(remove) {
                    remove
                } else if (wrapped && t.k == Empty || !wrapped && next == Coalesce)
                    && has(check)
                    && has(get)
                {
                    if wrapped {
                        emit(&[Not])?
                    }
                    read = true;
                    b"jahReadPresent"
                } else if !wrapped && next == Assign && has(set) {
                    let mut stop = end + 1;
                    while stop < ts.len() && !matches!(ts[stop].k, Semi | Comma | Rp | Rs | Eof) {
                        if matches!(ts[stop].k, Lp | Ls | Lb) {
                            stop = map[stop]
                        }
                        stop += 1;
                    }
                    if stop == end + 1 || stop >= ts.len() {
                        return Ok(None);
                    }
                    let direct = i == 0 || matches!(ts[i - 1].k, Semi | Rb | Lb | Silence);
                    write |= !direct;
                    emit(&[
                        receiver,
                        Member,
                        Name(if direct { set } else { b"jahStoreValue" }),
                        Lp,
                    ])?;
                    if stringify {
                        emit(&[Cast(crate::execution::CastKind::String)])?
                    }
                    emit(&[key, Comma])?;
                    extend(&mut out, &ts[end + 1..stop])?;
                    add(&mut out, Token { k: Rp, pos }, MAX)?;
                    i = stop;
                    used = true;
                    continue;
                } else if !wrapped
                    && has(get)
                    && matches!(
                        next,
                        Semi | Lp
                            | Rp
                            | Comma
                            | Rs
                            | Dot
                            | Add
                            | Sub
                            | Mul
                            | Div
                            | Eq
                            | LooseEq
                            | Member
                    )
                {
                    get
                } else {
                    return Ok(None);
                };
                emit(&[receiver, Member, Name(method), Lp])?;
                if stringify {
                    emit(&[Cast(crate::execution::CastKind::String)])?
                }
                emit(&[key, Rp])?;
                i = end + usize::from(wrapped);
                used = true;
                continue;
            }
        }
        add(&mut out, t, MAX)?;
        i += 1;
    }
    if !used {
        return Ok(None);
    }
    let mut result = Vec::new();
    let emit = |unit: &mut Vec<Token<'a>>, s: &'static [u8]| -> Result<()> {
        for mut t in super::super::lex_mode(s, false, true)?.0 {
            if t.k == Eof {
                continue;
            }
            if word(t.k, b"readKey") {
                t.k = Name(get)
            }
            if word(t.k, b"writeKey") {
                t.k = Name(set)
            }
            if word(t.k, b"checkKey") {
                t.k = Name(check)
            }
            t.pos = ts[d.start].pos;
            add(unit, t, MAX)?;
        }
        Ok(())
    };
    if offsets {
        emit(&mut result,b"<?php interface ArrayAccess {public function offsetGet($offset):mixed;public function offsetExists($offset):bool;public function offsetSet($offset,$value):void;public function offsetUnset($offset):void;}")?
    }
    extend(&mut result, &ts[..d.end])?;
    if read {
        emit(&mut result,b"<?php public function jahReadPresent($key){if($this->checkKey($key)){return $this->readKey($key);}return null;}")?;
    }
    if write {
        emit(&mut result,b"<?php public function jahStoreValue($key,$value){$this->writeKey($key,$value);return $value;}")?;
    }
    add(&mut result, ts[d.end], MAX)?;
    extend(&mut result, &out)?;
    Ok(Some(result))
}
