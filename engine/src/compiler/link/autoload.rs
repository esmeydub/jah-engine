//! A finite loader stack for closed modules. Registration order is known at
//! link time; the closure, its captures, lookup and invocation are executed
//! in the request. Hidden CV names cannot be created by a PHP identifier.
use super::variants::emit;
use super::*;

const SLOTS: [&[u8]; 8] = [
    b"\0spl0", b"\0spl1", b"\0spl2", b"\0spl3", b"\0spl4", b"\0spl5", b"\0spl6", b"\0spl7",
];

fn operation(k: K<'_>) -> bool {
    [
        b"spl_autoload_register".as_slice(),
        b"spl_autoload_unregister",
        b"spl_autoload_functions",
    ]
    .iter()
    .any(|n| word(k, n))
}

fn lookup(k: K<'_>) -> bool {
    word(k, b"class_exists") || word(k, b"interface_exists")
}

#[derive(Clone, Copy)]
struct Loader<'a> {
    slot: &'static [u8],
    named: Option<&'a [u8]>,
    // A recursive literal query inside a closure is admissible only if
    // every call to this closure requests that very class.
    recursive: Option<&'a [u8]>,
}

fn registration_site(ts: &[Token<'_>], i: usize, close: usize) -> bool {
    let boundary = |at: usize| at == 0 || matches!(ts[at - 1].k, Semi | Rb);
    let statement = token(ts, close + 1) == Semi
        && (boundary(i)
            || i >= 2 && boundary(i - 2) && matches!(ts[i - 2].k, Var(_)) && ts[i - 1].k == Assign);
    let dump = i >= 2
        && boundary(i - 2)
        && word(ts[i - 2].k, b"var_dump")
        && ts[i - 1].k == Lp
        && token(ts, close + 1) == Rp
        && token(ts, close + 2) == Semi;
    // A comma between echo operands imposes unconditional left-to-right
    // evaluation. Do not treat a comma nested in a call the same way.
    let operand = if i > 0 && matches!(ts[i - 1].k, Cast(_) | BoolCast) {
        i - 1
    } else {
        i
    };
    let echo = if operand > 0
        && matches!(ts[operand - 1].k, Echo | Comma)
        && matches!(token(ts, close + 1), Comma | Semi)
    {
        let start = ts[..operand]
            .iter()
            .rposition(|t| matches!(t.k, Semi | Rb))
            .map_or(0, |n| n + 1);
        token(ts, start) == Echo
            && ts[start..operand].iter().fold(0isize, |n, t| match t.k {
                Lp | Ls => n + 1,
                Rp | Rs => n - 1,
                _ => n,
            }) == 0
    } else {
        false
    };
    statement || dump || echo
}

// Keep the callback body and source positions intact except for recursive
// probes of the active class. PHP suppresses autoload for that name until
// the callback returns (including when it exits through an exception).
fn callback<'a>(
    out: &mut Vec<Token<'a>>,
    body: &[Token<'a>],
    map: &[usize],
    start: usize,
) -> Result<Option<&'a [u8]>> {
    let f = usize::from(token(body, 0) == Static);
    if token(body, f) != Function
        || token(body, f + 1) != Lp
        || body.last().is_none_or(|t| t.k != Rb)
    {
        return Err(fail());
    }
    let args = map[start + f + 1] - start;
    if args >= body.len() {
        return Err(fail());
    }
    let param = body[f + 2..args]
        .iter()
        .find_map(|t| if let Var(n) = t.k { Some(n) } else { None });
    let mut recursive: Option<&[u8]> = None;
    let mut i = 0;
    while i < body.len() {
        let t = body[i];
        if operation(t.k)
            || matches!(t.k, Class | Interface | Fn)
            || word(t.k, b"class_alias")
            || t.k == Function && i != f
        {
            return Err(fail());
        }
        if (word(t.k, b"__METHOD__") || word(t.k, b"__FUNCTION__"))
            && (i == 0 || !matches!(body[i - 1].k, Scope | Member | NullsafeMember))
            && !matches!(token(body, i + 1), Lp | Colon)
        {
            // For a top-level anonymous function the lexical identity uses
            // its declaration site, not the line on which this constant occurs.
            emit(
                out,
                body[f].pos,
                &[
                    Lp,
                    NameLiteral(b"{closure:"),
                    Dot,
                    Name(b"__FILE__"),
                    Dot,
                    NameLiteral(b":"),
                    Dot,
                    Name(b"__LINE__"),
                    Dot,
                    NameLiteral(b"}"),
                    Rp,
                ],
            )?;
            i += 1;
        } else if lookup(t.k) && token(body, i + 1) == Lp && token(body, i + 3) == Rp {
            match body[i + 2].k {
                Var(n) if Some(n) == param => {}
                Str(s, _)
                    if crate::execution::classes::identifier(s)
                        && recursive.is_none_or(|n| n.eq_ignore_ascii_case(s)) =>
                {
                    recursive = Some(s)
                }
                _ => return Err(fail()),
            }
            emit(out, t.pos, &[t.k, Lp, body[i + 2].k, Comma, False, Rp])?;
            i += 4;
        } else {
            add(out, t, MAX)?;
            i += 1;
        }
    }
    Ok(recursive)
}

fn dispatch<'a>(
    out: &mut Vec<Token<'a>>,
    loaders: &[Loader<'a>],
    op: K<'a>,
    arg: Token<'a>,
    pos: usize,
) -> Result<()> {
    let dynamic = matches!(arg.k, Var(_));
    let key = match arg.k {
        NameLiteral(_) => arg.k,
        Var(_) if loaders.iter().all(|l| l.recursive.is_none()) => {
            let saved = Var(b"\0splArg");
            emit(
                out,
                pos,
                &[
                    Lp,
                    Lp,
                    saved,
                    Assign,
                    Name(b"str_starts_with"),
                    Lp,
                    arg.k,
                    Comma,
                    NameLiteral(b"\\"),
                    Rp,
                    Question,
                    Name(b"substr"),
                    Lp,
                    arg.k,
                    Comma,
                    Num(b"1"),
                    Rp,
                    Colon,
                    arg.k,
                    Rp,
                    Ne,
                    NameLiteral(b""),
                    And,
                ],
            )?;
            saved
        }
        Str(raw, kind) => {
            let decoded = super::super::string_literal::decode(raw, kind, 32768, pos)?;
            let bytes = decoded.as_bytes();
            let name = bytes.strip_prefix(b"\\").unwrap_or(bytes);
            if name.is_empty() {
                return emit(out, pos, &[False]);
            }
            if !crate::execution::classes::qualified_identifier(name) {
                return Err(fail());
            }
            if !loaders
                .iter()
                .all(|l| l.recursive.is_none_or(|s| s.eq_ignore_ascii_case(name)))
            {
                return Err(fail());
            }
            if bytes == name {
                arg.k
            } else if raw.ends_with(name) {
                NameLiteral(&raw[raw.len() - name.len()..])
            } else {
                return Err(fail());
            }
        }
        _ => return Err(fail()),
    };
    // A class or interface already in the declaration table must suppress
    // callbacks even when the caller is testing the other declaration kind.
    emit(
        out,
        pos,
        &[
            Lp,
            Not,
            Name(b"class_exists"),
            Lp,
            key,
            Comma,
            False,
            Rp,
            And,
            Not,
            Name(b"interface_exists"),
            Lp,
            key,
            Comma,
            False,
            Rp,
            And,
            Lp,
        ],
    )?;
    for loader in loaders {
        // The callback's return value never decides the lookup result.
        emit(out, pos, &[Var(loader.slot), Lp, key, Rp, And, False, Or])?;
    }
    emit(
        out,
        pos,
        &[False, Rp, Or, op, Lp, key, Comma, False, Rp, Rp],
    )?;
    if dynamic {
        emit(out, pos, &[Rp])?
    }
    Ok(())
}

fn missing<'a>(ts: &[Token<'a>], defs: &[Decl<'a>], key: &[u8]) -> bool {
    !defs.iter().any(|d| d.id.eq_ignore_ascii_case(key))
        && crate::execution::ThrowableClass::named(key).is_none()
        && ![
            b"stdClass".as_slice(),
            b"Throwable",
            b"Closure",
            b"Fiber",
            b"Generator",
            b"self",
            b"static",
            b"parent",
        ]
        .iter()
        .any(|n| n.eq_ignore_ascii_case(key))
        && !ts
            .windows(2)
            .any(|p| word(p[0].k, b"enum") && word(p[1].k, key))
}

pub(super) fn lower<'a>(ts: Vec<Token<'a>>) -> Result<Vec<Token<'a>>> {
    if !ts.iter().any(|t| operation(t.k)) {
        return Ok(ts);
    }
    if ts.iter().any(|t| {
        t.k == Namespace || word(t.k, b"goto") || word(t.k, b"class_alias") || word(t.k, b"trait")
    }) {
        return Err(fail());
    }
    let map = pairs(&ts)?;
    let defs = declarations(&ts, &map)?;
    let mut loaders: Vec<Loader<'a>> = Vec::new();
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut function_end = 0usize;
    let mut i = 0;
    while i < ts.len() {
        let t = ts[i];
        let pos = t.pos;
        let prev = if i > 0 { ts[i - 1].k } else { Eof };
        if t.k == Function && i >= function_end {
            let o = (i + 1..ts.len())
                .find(|&j| matches!(ts[j].k, Semi | Lb))
                .ok_or_else(fail)?;
            function_end = if ts[o].k == Lb { map[o] } else { o };
        }
        if t.k == Lb {
            depth += 1
        }
        if t.k == Rb {
            depth = depth.checked_sub(1).ok_or_else(fail)?
        }
        let call = token(&ts, i + 1) == Lp
            && !matches!(prev, Function | Member | NullsafeMember | Scope | New);
        if call && operation(t.k) {
            let end = map[i + 1];
            if depth != 0 {
                return Err(fail());
            }
            if word(t.k, b"spl_autoload_functions") {
                if end != i + 2 {
                    return Err(fail());
                }
                emit(&mut out, pos, &[Ls])?;
                for loader in &loaders {
                    emit(&mut out, pos, &[Var(loader.slot), Comma])?;
                }
                emit(&mut out, pos, &[Rs])?;
            } else {
                if !registration_site(&ts, i, end) {
                    return Err(fail());
                }
                let mut stop = end;
                let prepend = if stop >= i + 7
                    && token(&ts, stop - 4) == Comma
                    && token(&ts, stop - 3) == True
                    && token(&ts, stop - 2) == Comma
                    && matches!(token(&ts, stop - 1), True | False)
                {
                    stop -= 4;
                    token(&ts, end - 1) == True
                } else {
                    if stop >= i + 5
                        && token(&ts, stop - 2) == Comma
                        && token(&ts, stop - 1) == True
                    {
                        stop -= 2;
                    }
                    false
                };
                let named = match token(&ts, i + 2) {
                    Str(s, _) if stop == i + 3 && crate::execution::classes::identifier(s) => {
                        Some(s)
                    }
                    _ => None,
                };
                let existing = named.and_then(|s| {
                    loaders
                        .iter()
                        .position(|l| l.named.is_some_and(|n| n.eq_ignore_ascii_case(s)))
                });
                if word(t.k, b"spl_autoload_unregister") {
                    if named.is_none() || stop != end {
                        return Err(fail());
                    }
                    if let Some(n) = existing {
                        let loader = loaders.remove(n);
                        emit(
                            &mut out,
                            pos,
                            &[Lp, Lp, Var(loader.slot), Assign, Null, Rp, Eq, Null, Rp],
                        )?;
                    } else {
                        emit(&mut out, pos, &[False])?;
                    }
                } else if existing.is_some() {
                    emit(&mut out, pos, &[True])?;
                } else {
                    let slot = *SLOTS
                        .iter()
                        .find(|&&slot| !loaders.iter().any(|l| l.slot == slot))
                        .ok_or_else(fail)?;
                    emit(&mut out, pos, &[Lp, Lp, Var(slot), Assign])?;
                    let recursive = if let Some(id) = named {
                        if !ts
                            .windows(2)
                            .any(|w| w[0].k == Function && word(w[1].k, id))
                        {
                            return Err(fail());
                        }
                        add(&mut out, ts[i + 2], MAX)?;
                        None
                    } else {
                        callback(&mut out, &ts[i + 2..stop], &map, i + 2)?
                    };
                    emit(&mut out, pos, &[Rp, Ne, Null, Rp])?;
                    add(
                        &mut loaders,
                        Loader {
                            slot,
                            named,
                            recursive,
                        },
                        SLOTS.len(),
                    )?;
                    if prepend {
                        loaders.rotate_right(1)
                    }
                }
            }
            i = end + 1;
            continue;
        }
        if i >= function_end
            && !loaders.is_empty()
            && t.k == New
            && matches!(token(&ts, i + 1), Name(_))
        {
            let id = name(ts[i + 1].k)?;
            if missing(&ts, &defs, id) {
                // New resolves a class before evaluating the constructor's
                // arguments. Keep this branch to no-argument constructions.
                let mut end = i + 2;
                if token(&ts, end) == Lp {
                    if token(&ts, end + 1) != Rp {
                        return Err(fail());
                    }
                    end += 2;
                }
                if !matches!(token(&ts, end), Semi | Comma | Rp | Rs) {
                    return Err(fail());
                }
                if loaders
                    .iter()
                    .any(|l| l.recursive.is_some_and(|q| !q.eq_ignore_ascii_case(id)))
                {
                    return Err(fail());
                }
                emit(&mut out, pos, &[Lp])?;
                dispatch(
                    &mut out,
                    &loaders,
                    Name(b"class_exists"),
                    Token {
                        k: NameLiteral(id),
                        pos,
                    },
                    pos,
                )?;
                emit(&mut out, pos, &[Or])?;
                variants::exception(
                    &mut out,
                    pos,
                    b"Error",
                    &[
                        NameLiteral(br#"Class ""#),
                        NameLiteral(id),
                        NameLiteral(br#"" not found"#),
                    ],
                )?;
                emit(&mut out, pos, &[Rp])?;
                i = end;
                continue;
            }
        }
        if call && lookup(t.k) {
            let end = map[i + 1];
            let disabled = end == i + 5
                && token(&ts, i + 3) == Comma
                && matches!(token(&ts, i + 4), False | Num(b"0"));
            if disabled || loaders.is_empty() {
                if end == i + 3 {
                    emit(&mut out, pos, &[t.k, Lp, ts[i + 2].k, Comma, False, Rp])?;
                } else {
                    extend(&mut out, &ts[i..=end])?
                }
            } else {
                if i < function_end {
                    return Err(fail());
                }
                if end != i + 3
                    && !(end == i + 5 && token(&ts, i + 3) == Comma && token(&ts, i + 4) == True)
                {
                    return Err(fail());
                }
                dispatch(&mut out, &loaders, t.k, ts[i + 2], pos)?;
            }
            i = end + 1;
            continue;
        }
        add(&mut out, t, MAX)?;
        i += 1;
    }
    Ok(out)
}
