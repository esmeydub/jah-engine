//! Retain declaration offsets across composition. A trait method can be
//! installed in several classes, each with a different override contract.
use super::*;
use crate::compiler::{classes, string_literal, DeclarationDiagnostic};
use crate::execution::class_authority::Visibility;
use crate::ByteString;

#[derive(Default)]
pub(in crate::compiler) struct Attributes {
    pub(in crate::compiler) dynamic: Vec<usize>,
    overrides: Vec<usize>,
    requirements: Vec<usize>,
    deprecated: Vec<(usize, ByteString)>,
}

fn suffix(ts: &[Token<'_>], strict: bool) -> Result<ByteString> {
    let mut fields: [Option<ByteString>; 2] = [None, None];
    let mut named = false;
    if ts.first().is_some_and(|t| t.k == Comma) {
        return Err(fail());
    }
    let args = if ts.last().is_some_and(|t| t.k == Comma) {
        &ts[..ts.len() - 1]
    } else {
        ts
    };
    for (index, arg) in args.split(|t| t.k == Comma).enumerate() {
        if args.is_empty() {
            break;
        }
        let (key, value) = match arg {
            [Token { k: Name(key), .. }, Token { k: Colon, .. }, value] => {
                named = true;
                (
                    match *key {
                        b"message" => 0,
                        b"since" => 1,
                        _ => return Err(fail()),
                    },
                    value,
                )
            }
            [v] if !named && index < 2 => (index, v),
            _ => return Err(fail()),
        };
        if fields[key].is_some() {
            return Err(fail());
        }
        let bytes = match value.k {
            Str(raw, kind) => string_literal::decode(raw, kind, 32768, value.pos)?,
            k => {
                let raw = match k {
                    Null => b"".as_slice(),
                    False if !strict => b"",
                    True if !strict => b"1",
                    Num(n)
                        if !strict
                            && n.iter().all(u8::is_ascii_digit)
                            && (n.len() == 1 || !n.starts_with(b"0"))
                            && n.len() < 19 =>
                    {
                        n
                    }
                    _ => return Err(fail()),
                };
                ByteString::from_bytes(raw, 32768).map_err(|_| fail())?
            }
        };
        fields[key] = Some(bytes);
    }
    let [message, since] = fields
        .each_ref()
        .map(|f| f.as_ref().map_or(b"".as_slice(), ByteString::as_bytes));
    ByteString::from_slices(
        &[
            if since.is_empty() { b"" } else { b" since " },
            since,
            if message.is_empty() { b"" } else { b", " },
            message,
        ],
        32768,
        32768,
    )
    .map_err(|_| fail())
}

impl Attributes {
    pub(in crate::compiler) fn collect<'a>(
        &mut self,
        ts: Vec<Token<'a>>,
        source: &[u8],
        strict: bool,
    ) -> Result<Vec<Token<'a>>> {
        let attr = |i: usize| {
            ts.get(i)
                .is_some_and(|t| t.k == Ls && source.get(t.pos) == Some(&b'#'))
        };
        if !(0..ts.len()).any(attr) {
            return Ok(ts);
        }
        let map = pairs(&ts)?;
        let unqualified = !ts.iter().any(|t| t.k == Namespace || t.k == Use);
        let mut out = Vec::new();
        let mut i = 0;
        while i < ts.len() {
            if !attr(i) {
                add(&mut out, ts[i], MAX)?;
                i += 1;
                continue;
            }
            let end = map[i];
            let mut decl = end + 1;
            while attr(decl) {
                decl = map[decl] + 1;
            }
            while modifier(token(&ts, decl)) {
                decl += 1;
            }
            let pos = ts.get(decl).ok_or_else(fail)?.pos;
            let mut at = i + 1;
            loop {
                if token(&ts, at) == NamespaceSeparator {
                    at += 1;
                } else if !unqualified {
                    return Err(fail());
                }
                let id = name(token(&ts, at))?;
                at += 1;
                let args = if token(&ts, at) == Lp {
                    let close = map[at];
                    if close >= end {
                        return Err(fail());
                    }
                    let args = &ts[at + 1..close];
                    at = close + 1;
                    args
                } else {
                    &ts[at..at]
                };
                if id.eq_ignore_ascii_case(b"AllowDynamicProperties")
                    && args.is_empty()
                    && ts[decl].k == Class
                    && !self.dynamic.contains(&pos)
                {
                    add(&mut self.dynamic, pos, 64)?;
                } else if ts[decl].k == Function && matches!(token(&ts, decl + 1), Name(_)) {
                    if id.eq_ignore_ascii_case(b"Override")
                        && args.is_empty()
                        && !self.overrides.contains(&pos)
                    {
                        add(&mut self.overrides, pos, CAP)?;
                    } else if id.eq_ignore_ascii_case(b"Deprecated")
                        && !self.deprecated.iter().any(|(p, _)| *p == pos)
                    {
                        add(&mut self.deprecated, (pos, suffix(args, strict)?), CAP)?;
                    } else {
                        return Err(fail());
                    }
                } else {
                    return Err(fail());
                }
                if at == end {
                    break;
                }
                if token(&ts, at) != Comma {
                    return Err(fail());
                }
                at += 1;
                if at == end {
                    break;
                }
            }
            i = end + 1;
        }
        // Remember direct abstract requirements before trait flattening
        // removes the duplicate signature. The composer checks compatibility.
        if !self.overrides.is_empty() && out.iter().any(|t| word(t.k, b"trait")) {
            let pairs = pairs(&out)?;
            let defs = declarations(&out, &pairs)?;
            let mut work = 1_000_000usize;
            for d in defs.iter().filter(|d| !d.is_trait) {
                let mut i = d.open + 1;
                while i < d.end {
                    if out[i].k == Use {
                        let mut j = i + 1;
                        while j < d.end && !matches!(out[j].k, Lb | Semi) {
                            work = work.checked_sub(defs.len()).ok_or_else(fail)?;
                            if let Some(origin) =
                                defs.iter().find(|t| t.is_trait && word(out[j].k, t.id))
                            {
                                let mut k = origin.open + 1;
                                while k < origin.end {
                                    work = work.checked_sub(1).ok_or_else(fail)?;
                                    if out[k].k == Function
                                        && out[first(&out, k)..k].iter().any(|t| t.k == Abstract)
                                    {
                                        let n = name(token(&out, k + 1))?;
                                        for p in d.open + 1..d.end {
                                            work = work
                                                .checked_sub(1 + self.overrides.len())
                                                .ok_or_else(fail)?;
                                            if out[p].k == Function
                                                && self.overrides.contains(&out[p].pos)
                                                && word(token(&out, p + 1), n)
                                            {
                                                add(&mut self.requirements, out[p].pos, CAP)?;
                                            }
                                        }
                                    }
                                    k = if out[k].k == Lb { pairs[k] + 1 } else { k + 1 };
                                }
                            }
                            j += 1;
                        }
                    }
                    i = if out[i].k == Lb { pairs[i] + 1 } else { i + 1 };
                }
            }
        }
        Ok(out)
    }
    pub(in crate::compiler) fn validate(
        &self,
        ts: &[Token<'_>],
        plans: &[classes::ClassPlan<'_>],
        anon: &[&[u8]],
        diag: &mut Option<DeclarationDiagnostic>,
    ) -> Result<()> {
        if self.overrides.is_empty() {
            return Ok(());
        }
        for (index, t) in ts.iter().enumerate() {
            if t.k != Function || !self.overrides.contains(&t.pos) {
                continue;
            }
            let (plan, method) = plans
                .iter()
                .find_map(|p| {
                    p.methods
                        .iter()
                        .find(|m| m.declaration == index)
                        .map(|m| (p, m))
                })
                .ok_or_else(fail)?;
            let parent = plan
                .parent
                .and_then(|p| classes::resolve_method(plans, p, method.name));
            let matched = parent.is_some_and(|(_, m)| {
                m.visibility != Visibility::Private
                    && (!method.name.eq_ignore_ascii_case(b"__construct") || m.is_abstract)
            }) || plans.iter().enumerate().any(|(i, _)| {
                plan.interfaces & (1u64 << i) != 0
                    && classes::resolve_method(plans, i, method.name).is_some()
            });
            if !matched && !self.requirements.contains(&t.pos) {
                let anonymous = anon.contains(&plan.name);
                let owner = if anonymous {
                    plan.parent
                        .map(|i| plans[i].name)
                        .or_else(|| {
                            ts[plan.declaration..plan.opening].windows(2).find_map(|w| {
                                match (w[0].k, w[1].k) {
                                    (Implements, Name(n)) => Some(n),
                                    _ => None,
                                }
                            })
                        })
                        .unwrap_or(b"class")
                } else {
                    plan.name
                };
                let message = ByteString::from_slices(
                    &[
                        owner,
                        if anonymous { b"@anonymous" } else { b"" },
                        b"::",
                        method.name,
                        b"() has #[\\Override] attribute, but no matching parent method exists",
                    ],
                    8192,
                    8192,
                )
                .map_err(|_| fail())?;
                *diag = Some(DeclarationDiagnostic {
                    active_file: true,
                    parse: false,
                    message,
                });
                return Err(err(t.pos, "missing override target"));
            }
        }
        Ok(())
    }
    pub(in crate::compiler) fn notice(
        &self,
        pos: usize,
        class: Option<&[u8]>,
        name: &[u8],
    ) -> Result<Option<ByteString>> {
        let Some((_, suffix)) = self.deprecated.iter().find(|(p, _)| *p == pos) else {
            return Ok(None);
        };
        let parts: &[&[u8]] = if let Some(owner) = class {
            &[
                b"Method ",
                owner,
                b"::",
                name,
                b"() is deprecated",
                suffix.as_bytes(),
            ]
        } else {
            &[b"Function ", name, b"() is deprecated", suffix.as_bytes()]
        };
        ByteString::from_slices(parts, 32768, 32768)
            .map(Some)
            .map_err(|_| fail())
    }
}
