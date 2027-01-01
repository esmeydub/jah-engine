//! Direct, resolved inheritance edges. Missing types do not prove a conflict.
use super::super::diagnostics;
use super::{seek, spelling, Class, Context, Map, Request, Tokens, OUTPUT_LIMIT, R, T, V};
use crate::ini::Settings;
use std::rc::Rc;
mod signature;
mod native;
pub(super) use native::native_date_constant;
use signature::Signature;

pub(super) struct Prototype {
    line: u32,
    static_: bool,
    result: String,
}
impl Prototype {
    pub(super) fn read(t: &Tokens, left: usize, end: usize, skip: bool) -> Option<Rc<Self>> {
        if skip {
            return None;
        }
        let line = t[..left]
            .iter()
            .find(|v| v.s() == "function")?
            .source_line()?;
        let tail = &t[left + 1..end];
        let result = seek(tail, ":")
            .map(|i| spelling(&tail[i + 1..]))
            .unwrap_or_default();
        Some(Rc::new(Self {
            line,
            result,
            static_: seek(&t[..left], "static").is_ok(),
        }))
    }
}
#[derive(Clone, Copy, Eq, PartialEq, Default)]
pub(super) struct Modifiers {
    private: bool,
    protected: bool,
    final_: bool,
}
impl Modifiers {
    pub(super) fn visibility(self) -> &'static str {
        if self.private { "private" } else if self.protected { "protected" } else { "public" }
    }

    pub(super) fn is_final(self) -> bool {
        self.final_
    }

    pub(super) fn inherited(self) -> bool {
        !self.private
    }

    pub(super) fn read(t: &Tokens) -> Self {
        Self {
            private: seek(t, "private").is_ok(),
            protected: seek(t, "protected").is_ok(),
            final_: seek(t, "final").is_ok(),
        }
    }
}
#[derive(Default)]
pub(super) struct Composition {
    pub(super) methods: Vec<String>,
    pub(super) traits: Vec<String>,
}
fn differs(a: &V, b: &V) -> bool {
    match (a, b) {
        (V::Int(a), V::Int(b)) => a != b,
        (V::Float(a), V::Float(b)) => a != b,
        (V::Bool(a), V::Bool(b)) => a != b,
        (V::Bytes(a), V::Bytes(b)) => a.as_bytes() != b.as_bytes(),
        (V::Null, V::Null) => false,
        _ => std::mem::discriminant(a) != std::mem::discriminant(b),
    }
}
impl Request {
    pub(super) fn composition_error(&mut self, ctx: &Context, line: u32, message: String) -> R<()> {
        if self.settings.displays(Settings::E_ERROR) {
            diagnostics::render_at(
                &mut self.output,
                OUTPUT_LIMIT,
                ctx.file.as_os_str().as_encoded_bytes(),
                line,
                b"\nFatal error: ",
                &[message.as_bytes()],
            )
            .map_err(|_| "diagnostic limit")?;
        }
        self.exit_status = Some(255);
        Err("class composition failed".into())
    }
    fn check_final_method_overrides(
        &mut self, context: &Context, class: &Class, own_methods: &[String], line: u32,
    ) -> R<()> {
        for name in own_methods {
            let mut base = class.base.as_str();
            while let Some(owner) = self.classes.get(&base.to_ascii_lowercase()) {
                self.work = self.work.checked_sub(1).ok_or("final method override work limit")?;
                if let Some(method) = owner.methods.get(name).filter(|method| method.visibility != "private" || name == "__construct") {
                    if method.ctx.final_function {
                        let message = format!("Cannot override final method {}::{}()", owner.declared, method.ctx.function);
                        let line = class.methods.get(name).and_then(|method| method.ctx.declaration_line).unwrap_or(line);
                        return self.composition_error(context, line, message);
                    }
                    break;
                }
                base = &owner.base;
            }
        }
        Ok(())
    }

    fn inherited_abstract_constructor<'a>(classes: &'a Map<String, Class>, mut owner: &'a Class) -> Option<(&'a Class, &'a Rc<super::Function>)> {
        loop {
            if let Some(method) = owner.signatures.get("__construct").filter(|method| method.visibility != "private") {
                return Some((owner, method));
            }
            owner = classes.get(&owner.base.to_ascii_lowercase())?;
        }
    }

    pub(super) fn check_composition(
        &mut self,
        ctx: &Context,
        c: &mut Class,
        mut plan: Composition,
        token: &T,
    ) -> R<()> {
        let Some(line) = token.source_line() else {
            return Ok(());
        };
        self.check_native_overrides(ctx, c, line)?;
        self.check_final_method_overrides(ctx, c, &plan.methods, line)?;
        let parent = self.classes.get(&c.base.to_ascii_lowercase());
        if let Some(base) = parent {
            for k in c.modifiers.keys() {
                if base.modifiers.get(k).is_some_and(|x| x.final_) {
                    return self.composition_error(
                        ctx,
                        line,
                        format!(
                            "{}::{k} cannot override final constant {}::{k}",
                            c.declared, base.declared
                        ),
                    );
                }
            }
        }
        let mut imported = Map::new();
        for name in &plan.traits {
            let Some(tr) = self.classes.get(name) else {
                continue;
            };
            for (k, flags) in &tr.modifiers {
                let owner = if c.modifiers.contains_key(k) {
                    Some(&*c)
                } else {
                    imported.get(k).copied().or_else(|| {
                        parent.filter(|p| p.modifiers.get(k).is_some_and(|x| !x.private))
                    })
                };
                if let Some(prev) = owner {
                    if prev.modifiers[k] != *flags || differs(&prev.constants[k], &tr.constants[k])
                    {
                        return self.composition_error(ctx,line,format!("{} and {} define the same constant ({k}) in the composition of {}. However, the definition differs and is considered incompatible. Class was composed",prev.declared,tr.declared,c.declared));
                    }
                }
                imported.insert(k, tr);
            }
        }
        for (k, owner) in imported {
            c.modifiers.entry(k.clone()).or_insert(owner.modifiers[k]);
        }
        if c.kind == "class" {
            for name in &plan.traits {
                let Some(tr) = self.classes.get(name) else {
                    continue;
                };
                if let Some(base) = parent {
                    for name in tr.signatures.keys() {
                        if !c.methods.contains_key(name)
                            && base
                                .methods
                                .get(name)
                                .is_some_and(|m| m.visibility != "private")
                        {
                            plan.methods.push(name.clone())
                        }
                    }
                }
                let missing = tr
                    .signatures
                    .iter()
                    .filter(|(k, f)| {
                        f.visibility == "private"
                            && !c.methods.contains_key(*k)
                            && !parent.is_some_and(|p| {
                                p.methods.get(*k).is_some_and(|m| m.visibility != "private")
                            })
                    })
                    .collect::<Vec<_>>();
                if let [(_, fun)] = missing.as_slice() {
                    return self.composition_error(
                        ctx,
                        line,
                        format!(
                            "Class {} must implement 1 abstract private method ({}::{})",
                            c.declared, c.declared, fun.ctx.function
                        ),
                    );
                }
            }
        }
        if plan.methods.is_empty() {
            return Ok(());
        }
        for base in parent.into_iter().chain(
            c.interfaces
                .iter()
                .chain(&plan.traits)
                .filter_map(|name| self.classes.get(&name.to_ascii_lowercase())),
        ) {
            for key in &plan.methods {
                self.work = self.work.checked_sub(1).ok_or("method comparison limit")?;
                let (base, old) = if key == "__construct" && base.kind != "trait" {
                    let Some(pair) = Self::inherited_abstract_constructor(&self.classes, base) else { continue };
                    pair
                } else {
                    let old = base.signatures.get(key).or_else(|| {
                        base.methods.get(key).filter(|f| base.kind != "trait" && f.visibility != "private")
                    });
                    let Some(old) = old else { continue };
                    (base, old)
                };
                let Some(new) = c.methods.get(key).or_else(|| parent?.methods.get(key)) else {
                    continue;
                };
                let cost = old.params.len() + new.params.len();
                if cost > 256 {
                    continue;
                }
                self.work = self.work.checked_sub(cost).ok_or("signature work limit")?;
                let owner = if base.kind == "trait" { &*c } else { base };
                let (Some(a), Some(b)) = (Signature::parse(new, c), Signature::parse(old, owner))
                else {
                    continue;
                };
                if let (Some(src), Some(target)) = (&old.contract, &new.contract) {
                    if base.kind != "trait"
                        && old.visibility == "public"
                        && new.visibility != "public"
                    {
                        return self.composition_error(
                            ctx,
                            target.line,
                            format!(
                                "Access level to {}::{}() must be public (as in class {})",
                                c.declared, new.ctx.function, base.declared
                            ),
                        );
                    }
                    if src.static_ != target.static_ {
                        let (before, after) = if src.static_ {
                            ("static", "non static")
                        } else {
                            ("non static", "static")
                        };
                        return self.composition_error(
                            ctx,
                            target.line,
                            format!(
                                "Cannot make {before} method {}() {after} in class {}",
                                old.ctx.method, c.declared
                            ),
                        );
                    }
                }
                let mut unavailable = None;
                let message = match a.compatible(self, &b, c, base, &mut unavailable) {
                    Some(false) => Some(format!(
                        "Declaration of {} must be compatible with {}",
                        a.render(base.kind != "interface"), b.render(false),
                    )),
                    None if self.stack.is_empty() => {
                        unavailable.map(|unavailable| {
                            format!("Could not check compatibility between {} and {}, because class {unavailable} is not available",
                                a.render(base.kind != "interface"), b.render(false))
                        })
                    }
                    _ => None,
                };
                if let Some(message) = message {
                    let line = new.contract.as_ref().map_or(line, |p| p.line);
                    return self.composition_error(ctx, line, message);
                }
            }
        }
        Ok(())
    }
}
