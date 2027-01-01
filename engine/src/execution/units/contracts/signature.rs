//! Parse only the closed signatures needed for a method comparison.
use super::super::{parts, s, spelling, Class, Context, Function, Request, Tokens};

struct Param {
    ty: String,
    by_ref: bool,
    rest: bool,
    default: Option<String>,
    name: String,
}

fn default(t: &Tokens, ctx: &Context) -> Option<String> {
    if t.len() == 3 && s(t, 1) == "::" {
        if s(t, 2) == "{" {
            return Some("<expression>".into());
        }
        if s(t, 2).eq_ignore_ascii_case("class") {
            return Some(format!("'{}'", ctx.resolve(s(t, 0))));
        }
        return Some(format!("{}::{}", ctx.resolve(s(t, 0)), s(t, 2)));
    }
    if t.len() == 2 && s(t, 0) == "array" && s(t, 1) == "(" {
        return Some(
            if t[1].body().is_empty() {
                "[]"
            } else {
                "[...]"
            }
            .into(),
        );
    }
    if t.len() > 1
        && t.iter().all(|v| {
            matches!(v.s(), "\\" | "::")
                || v.s()
                    .bytes()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == b'_')
        })
    {
        let name = spelling(t);
        return Some(name.trim_start_matches('\\').to_string());
    }
    if t.len() != 1 {
        return Some("<expression>".into());
    }
    let v = &t[0];
    if let Some(bytes) = v
        .binary()
        .or_else(|| v.s().strip_prefix(['\'', '"']).map(str::as_bytes))
    {
        let text = std::str::from_utf8(bytes).ok()?;
        return Some(if text.len() > 10 {
            format!("'{}...'", text.get(..10)?)
        } else {
            format!("'{text}'")
        });
    }
    Some(match v.s() {
        "[" if v.body().is_empty() => "[]".into(),
        "[" => "[...]".into(),
        n if n.parse::<i64>().is_ok() => n.into(),
        n if n.parse::<f64>().is_ok() => {
            let mut out = Vec::new();
            crate::execution::append_float(&mut out, n.parse().ok()?, 128).ok()?;
            String::from_utf8(out).ok()?
        }
        n if n.eq_ignore_ascii_case("null") => "null".into(),
        n => ctx
            .imported_constants
            .get(n)
            .map_or_else(|| n.trim_start_matches('\\').to_owned(), |v| v.to_string()),
    })
}
impl Param {
    fn parse(t: &Tokens, ctx: &Context) -> Option<Self> {
        let pos = t.iter().position(|v| v.s().starts_with('$'))?;
        let mut end = pos;
        let rest = end > 0 && s(t, end - 1) == "...";
        end -= usize::from(rest);
        let by_ref = end > 0 && s(t, end - 1) == "&";
        end -= usize::from(by_ref);
        if t[..end].iter().any(|v| {
            matches!(
                v.s(),
                "[" | "readonly" | "private" | "protected" | "public" | "(" | "&"
            )
        }) {
            return None;
        }
        let mut ty = spelling(&t[..end]);
        let default = if s(t, pos + 1) == "=" {
            Some(default(&t[pos + 2..], ctx)?)
        } else {
            None
        };
        if default.as_deref() == Some("null")
            && !ty.is_empty()
            && ty != "mixed"
            && ty != "null"
            && !ty.starts_with('?')
            && !ty.contains('|')
        {
            ty.insert(0, '?')
        }
        Some(Self {
            ty,
            by_ref,
            rest,
            default,
            name: t[pos].s().into(),
        })
    }
    fn render(&self) -> String {
        let mut out = self.ty.clone();
        if !out.is_empty() {
            out.push(' ')
        }
        if self.by_ref {
            out.push('&')
        }
        if self.rest {
            out.push_str("...")
        }
        out.push_str(&self.name);
        if let Some(v) = &self.default {
            out.push_str(" = ");
            out.push_str(v)
        }
        out
    }
}
fn atoms(ty: &str) -> impl Iterator<Item = &str> {
    let bare = ty.strip_prefix('?').unwrap_or(ty);
    bare.split('|').chain(ty.starts_with('?').then_some("null"))
}
fn simple(a: &str) -> bool {
        matches!(
            a,
            "string"
                | "float"
                | "int"
                | "bool"
                | "false"
                | "true"
                | "array"
                | "null"
                | "void"
                | "object"
                | "callable"
                | "iterable"
                | "mixed"
                | "static"
                | "never"
        )
}

fn subtype(
    request: &Request, child: &str, base: &str, new: &Class, old: &Class,
    unavailable: &mut Option<String>,
) -> Option<bool> {
    if base.is_empty() || child == "never" || child == base {
        return Some(true);
    }
    if child.is_empty() {
        return Some(false);
    }
    if child != base
        && !simple(child)
        && !simple(base)
        && !child.contains(['|', '?', '&'])
        && !base.contains(['|', '?', '&'])
    {
        if child.eq_ignore_ascii_case(&new.declared)
            && (base.eq_ignore_ascii_case(&new.base)
                || !old.base.is_empty() && base.eq_ignore_ascii_case(&old.base))
        {
            return Some(true);
        }
        if base.eq_ignore_ascii_case(&new.declared) && child.eq_ignore_ascii_case(&new.base)
            || !old.base.is_empty()
                && base.eq_ignore_ascii_case(&old.declared)
                && child.eq_ignore_ascii_case(&old.base)
        {
            return Some(false);
        }
    }
    for current in atoms(child) {
        let mut unresolved = false;
        let mut missing = None;
        let compatible = atoms(base).any(|required| {
            if current.eq_ignore_ascii_case(required)
                || required == "mixed" && current != "void"
                || required == "bool" && matches!(current, "true" | "false")
                || required == "iterable" && current == "array"
                || required == "object" && !simple(current)
            {
                return true;
            }
            if required == "static" {
                return false;
            }
            let current = if current == "static" { &new.declared } else { current };
            if required == "object" && !simple(current) {
                return true;
            }
            if !simple(current) && (!simple(required) || required == "iterable") {
                let required = if required == "iterable" { "Traversable" } else { required };
                let current = current.trim_start_matches('\\');
                let required = required.trim_start_matches('\\');
                if current.eq_ignore_ascii_case(&new.declared) {
                    if new.base.eq_ignore_ascii_case(required)
                        || !new.base.is_empty() && request.is_a(&new.base, required)
                        || new.interfaces.iter().any(|interface| request.is_a(interface, required))
                    {
                        return true;
                    }
                }
                if request.is_a(current, required) || request.composing_subtype(current, required) {
                    return true;
                }
                if !request.known(required) || !request.known(current) && !current.eq_ignore_ascii_case(&new.declared) {
                    unresolved = true;
                    if missing.is_none() {
                        missing = [current, required].into_iter().find(|name| {
                            !name.eq_ignore_ascii_case(&new.declared)
                                && !request.known(name) && !request.has_pending_class(name)
                                && !request.is_composing_class(name)
                        });
                    }
                }
            }
            false
        });
        if !compatible {
            if unavailable.is_none() {
                *unavailable = missing.map(str::to_owned);
            }
            return if unresolved { None } else { Some(false) };
        }
    }
    Some(true)
}
pub(super) struct Signature<'a> {
    params: Vec<Param>,
    class: &'a str,
    name: &'a str,
    label: &'a str,
    returns_ref: bool,
    result: String,
}
impl<'a> Signature<'a> {
    pub(super) fn parse(fun: &'a Function, owner: &Class) -> Option<Self> {
        let proto = fun.contract.as_deref()?;
        // The flat union relation cannot prove an intersection or DNF mismatch.
        if proto.result.contains(['&', '(']) {
            return None;
        }
        let normalize = |ty: &str| {
            let bare = ty.strip_prefix('?').unwrap_or(ty);
            let mut types = bare.split('|').map(|atom| {
                let lower = atom.to_ascii_lowercase();
                match lower.as_str() {
                    "self" => owner.declared.clone(),
                    "parent" => owner.base.clone(),
                    "" | "string" | "float" | "int" | "bool" | "false" | "true" | "array" |
                    "null" | "void" | "object" | "callable" | "iterable" | "mixed" | "static" | "never" => lower,
                    _ => fun.ctx.resolve(atom),
                }
            }).collect::<Vec<_>>();
            let order = [
                "static", "object", "array", "string", "int", "float", "bool", "false", "true",
                "null",
            ];
            types.sort_by_key(|name| order.iter().position(|known| *known == name).map_or(0, |i| i + 1));
            let mut signature = types.join("|");
            if ty.starts_with('?') {
                signature.insert(0, '?');
            }
            signature
        };
        let mut params = parts(&fun.params)
            .map(|p| Param::parse(p, &fun.ctx))
            .collect::<Option<Vec<_>>>()?;
        if let Some(end) = params.iter().rposition(|p| p.default.is_none() && !p.rest) {
            for p in &mut params[..end] {
                p.default = None
            }
        }
        for p in &mut params {
            p.ty = normalize(&p.ty)
        }
        Some(Self {
            params,
            class: &fun.ctx.class,
            name: &fun.ctx.function,
            label: &fun.ctx.method,
            returns_ref: fun.ctx.returns_ref,
            result: normalize(&proto.result),
        })
    }
    pub(super) fn compatible(
        &self, request: &Request, base: &Self, new: &Class, old: &Class,
        unavailable: &mut Option<String>,
    ) -> Option<bool> {
        match (
            self.accepts_parameters(request, base, new, old, unavailable),
            self.accepts_result(request, base, new, old, unavailable),
        ) {
            (Some(false), _) | (_, Some(false)) => Some(false),
            (Some(true), Some(true)) => Some(true),
            _ => None,
        }
    }
    pub(super) fn accepts_parameters(
        &self, request: &Request, base: &Self, new: &Class, old: &Class,
        unavailable: &mut Option<String>,
    ) -> Option<bool> {
        let required = |p: &[Param]| {
            p.iter()
                .rposition(|v| v.default.is_none() && !v.rest)
                .map_or(0, |x| x + 1)
        };
        if !self.returns_ref && base.returns_ref
            || required(&self.params) > required(&base.params)
        {
            return Some(false);
        }
        let rest = self.params.last().filter(|p| p.rest);
        if base.params.last().is_some_and(|v| v.rest) && rest.is_none() {
            return Some(false);
        }
        let mut unresolved = false;
        for i in 0..base.params.len().max(self.params.len()) {
            let Some(p) = base
                .params
                .get(i)
                .or_else(|| base.params.last().filter(|v| v.rest))
            else {
                break;
            };
            let Some(c) = self.params.get(i).or(rest) else {
                return Some(false);
            };
            if p.by_ref != c.by_ref {
                return Some(false);
            }
            match subtype(request, &p.ty, &c.ty, new, old, unavailable) {
                Some(false) => return Some(false),
                None => unresolved = true,
                Some(true) => {}
            }
        }
        (!unresolved).then_some(true)
    }
    pub(super) fn accepts_result(
        &self, request: &Request, base: &Self, new: &Class, old: &Class,
        unavailable: &mut Option<String>,
    ) -> Option<bool> {
        subtype(request, &self.result, &base.result, new, old, unavailable)
    }
    pub(super) fn native(
        class: &'a str, name: &'a str, result: &str, params: &[(&str, &str, Option<&str>)],
    ) -> Self {
        Self {
            class, name, label: name, returns_ref: false, result: result.into(),
            params: params.iter().map(|(name, ty, default)| Param {
                ty: (*ty).into(), by_ref: false, rest: false, default: default.map(str::to_owned),
                name: format!("${name}"),
            }).collect(),
        }
    }
    pub(super) fn render(&self, origin: bool) -> String {
        let pre = if self.returns_ref { "& " } else { "" };
        let args = self
            .params
            .iter()
            .map(Param::render)
            .collect::<Vec<_>>()
            .join(", ");
        let mut label = if origin {
            format!("{pre}{}({args})", self.label)
        } else {
            format!(
                "{pre}{}::{}({args})",
                self.class, self.name
            )
        };
        if !self.result.is_empty() {
            label.push_str(": ");
            label.push_str(&self.result)
        }
        label
    }
}
