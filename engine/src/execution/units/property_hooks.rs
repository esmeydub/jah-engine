//! Parse hook declarations and resolve their obligations when composing classes.
mod dispatch;
use super::*;

type Key = (String, bool);

#[derive(Clone)]
struct Requirement {
    owner: String,
    property: String,
    setter: bool,
    by_reference: bool,
}

#[derive(Default)]
pub(super) struct Contracts {
    requirements: Vec<Requirement>,
    finals: HashSet<Key>,
    overrides: Vec<(Key, Option<u32>)>,
    pub(super) readonly: HashSet<String>,
}

impl Contracts {
    pub(super) fn import_trait(&mut self, source: &Self, class: &str) {
        self.finals.extend(source.finals.iter().cloned());
        self.overrides.extend(source.overrides.iter().cloned());
        self.readonly.extend(source.readonly.iter().cloned());
        self.requirements
            .extend(source.requirements.iter().cloned().map(|mut requirement| {
                requirement.owner = class.into();
                requirement
            }));
    }
}

fn uses_backing_value(tokens: &Tokens, name: &str) -> bool {
    let mut at = 0;
    while at < tokens.len() {
        let tail = &tokens[at..];
        let word = s(tail, 0);
        if !matches!(s(tokens, at.wrapping_sub(1)), "::" | "->" | "?->") {
            if matches!(word, "function" | "class") {
                if let Ok(end) = seek(tail, "{") {
                    at += end + 1;
                    continue;
                }
            }
            if word == "fn" {
                let end = tail.iter().position(|token| matches!(token.s(), ";" | ","))
                    .unwrap_or(tail.len());
                at += end + usize::from(end < tail.len());
                continue;
            }
        }
        if word == "$this" && s(tail, 1) == "->" && s(tail, 2) == name
            || uses_backing_value(tail[0].body(), name)
        {
            return true;
        }
        at += 1;
    }
    false
}

fn label(setter: bool) -> &'static str {
    if setter {
        "set"
    } else {
        "get"
    }
}

impl Request {
    pub(super) fn declare_hooks(
        &mut self,
        decl: &mut Class,
        ctx: &Context,
        name: &str,
        mut code: &Tokens,
        defaulted: bool,
    ) -> R<bool> {
        let mut backed = false;
        if code.is_empty() {
            return Err("missing hooks".into());
        }
        while !code.is_empty() {
            let first = &code[0];
            let mut final_hook = false;
            let mut override_hook = false;
            let mut attributes = Vec::new();
            loop {
                match s(code, 0) {
                    "final" => final_hook = true,
                    "[" => {
                        attributes.push(code[0].clone());
                        override_hook |= code[0].body().iter().any(|attribute| {
                            attribute
                                .s()
                                .trim_start_matches('\\')
                                .eq_ignore_ascii_case("Override")
                        });
                    }
                    _ => break,
                }
                code = &code[1..];
            }
            let returns_ref = s(code, 0) == "&";
            if returns_ref {
                code = &code[1..];
            }
            let setter = match s(code, 0) {
                "set" => true,
                "get" => false,
                _ => return Err("unsupported property hook".into()),
            };
            code = &code[1..];
            let mut parameter = "$value".to_owned();
            let mut parameter_contract = None;
            let mut sensitive_parameter = false;
            if setter {
                if s(code, 0) == "(" {
                    let signature = code[0].body();
                    let position = signature.iter().position(|item| item.s().starts_with('$'))
                        .ok_or("hook parameter")?;
                    parameter = signature[position].s().to_owned();
                    parameter_contract = call_types::Contract::read(&signature[..position], false);
                    let attribute_end = signature[..position].iter().take_while(|token| token.s() == "[").count();
                    sensitive_parameter = super::sensitive_arguments::has_sensitive_attribute(ctx, &signature[..attribute_end]);
                    code = &code[1..];
                } else {
                    parameter_contract = decl.field_contracts.get(name).map(|(ty, _)| ty.clone());
                }
            }
            let result_contract = if setter {
                None
            } else {
                decl.field_contracts.get(name).map(|(ty, _)| {
                    Rc::new(call_types::ResultContract::Value(ty.clone()))
                })
            };
            let key = (name.to_owned(), setter);
            if s(code, 0) == ";" {
                decl.hook_contract.requirements.push(Requirement {
                    owner: ctx.class.clone(),
                    property: name.into(),
                    setter,
                    by_reference: returns_ref && !setter,
                });
                code = &code[1..];
                continue;
            }
            if final_hook {
                decl.hook_contract.finals.insert(key.clone());
            }
            if override_hook {
                decl.hook_contract
                    .overrides
                    .push((key.clone(), first.source_line()));
            }
            let short = s(code, 0) == "=>";
            let body = if short {
                let end = seek(code, ";")?;
                let body: Code = Rc::from(&code[1..end]);
                code = &code[end + 1..];
                body
            } else if s(code, 0) == "{" {
                let body = code[0].body_code();
                code = &code[1..];
                body
            } else {
                return Err("hook body".into());
            };
            backed |= setter && short || uses_backing_value(&body, name);
            self.validate_parent_hook_scope(ctx, &body, Some((name, setter)))?;
            let mut ctx = ctx.clone();
            ctx.returns_ref = returns_ref && !setter;
            ctx.property = name.to_string();
            ctx.declaration_line = first.source_line();
            ctx.function = format!("${}::{}", name, if setter { "set" } else { "get" });
            ctx.method = format!("{}::{}", ctx.class, ctx.function);
            if decl
                .hooks
                .insert(
                    key,
                    Rc::new(Accessor {
                        ctx,
                        attributes: attributes.into(),
                        body: Body::new(body),
                        short,
                        parameter,
                        parameter_contract,
                        sensitive_parameter,
                        result_contract,
                    }),
                )
                .is_some()
            {
                return Err("duplicate hook".into());
            }
        }
        backed |= self.parent_field(&decl.base, name);
        let getter_key = (name.to_owned(), false);
        let setter_key = (name.to_owned(), true);
        if backed && decl.hooks.contains_key(&setter_key) {
            if let Some(getter) = decl.hooks.get(&getter_key).filter(|getter| getter.ctx.returns_ref) {
                return self.composition_error(
                    ctx,
                    getter.ctx.declaration_line.unwrap_or_else(|| self.call_trace.current_line()),
                    format!("Get hook of backed property {}::{name} with set hook may not return by reference", ctx.class),
                ).map(|()| false);
            }
        }
        if defaulted && !backed {
            return self
                .composition_error(
                    ctx,
                    self.call_trace.current_line(),
                    format!(
                        "Cannot specify default value for virtual hooked property {}::${name}",
                        ctx.class
                    ),
                )
                .map(|()| false);
        }
        Ok(backed)
    }

    pub(super) fn hooked_property_owner(&self, class: &str, property: &str) -> Option<&str> {
        let mut parent = class;
        let key = property.to_owned();
        while let Some(decl) = self.classes.get(&parent.to_ascii_lowercase()) {
            if decl.hooks.contains_key(&(key.clone(), false))
                || decl.hooks.contains_key(&(key.clone(), true))
            {
                return Some(&decl.declared);
            }
            parent = &decl.base;
        }
        None
    }

    fn parent_field(&self, base: &str, property: &str) -> bool {
        let mut parent = base;
        while let Some(decl) = self.classes.get(&parent.to_ascii_lowercase()) {
            if decl.fields.contains_key(property)
                && decl
                    .visibility
                    .get(property)
                    .is_none_or(|access| access != "private")
            {
                return true;
            }
            parent = &decl.base;
        }
        false
    }

    fn parent_hook(&self, base: &str, key: &Key, final_only: bool) -> Option<&Class> {
        let mut parent = base;
        while let Some(decl) = self.classes.get(&parent.to_ascii_lowercase()) {
            if decl
                .visibility
                .get(&key.0)
                .is_none_or(|access| access != "private")
                && if final_only {
                    decl.hook_contract.finals.contains(key)
                } else {
                    decl.hooks.contains_key(key)
                        || decl.fields.contains_key(&key.0)
                        || decl
                            .hook_contract
                            .requirements
                            .iter()
                            .any(|r| r.property == key.0 && r.setter == key.1)
                }
            {
                return Some(decl);
            }
            parent = &decl.base;
        }
        None
    }

    pub(super) fn check_hooks(&mut self, ctx: &Context, decl: &mut Class, token: &T) -> R<()> {
        let line = token.source_line().unwrap_or(1);
        for key in decl.hooks.keys() {
            if let Some(parent) = self.parent_hook(&decl.base, key, true) {
                let message = format!(
                    "Cannot override final property hook {}::${}::{}()",
                    parent.declared,
                    key.0,
                    label(key.1)
                );
                return self.composition_error(ctx, line, message);
            }
        }
        for name in &decl.property_order {
            for setter in [false, true] {
                let key = (name.clone(), setter);
                let Some(accessor) = decl.hooks.get(&key) else { continue };
                if let Some(base) = self.parent_hook(&decl.base, &key, false) {
                    if let Some(prototype) = base.hooks.get(&key) {
                        if let Some(error) = self.accessor_variance_error(decl, base, name, setter, accessor, prototype) {
                            return self.composition_error(ctx, accessor.ctx.declaration_line.unwrap_or(line), error);
                        }
                    }
                }
            }
        }
        for (key, source_line) in &decl.hook_contract.overrides {
            let matches = self.parent_hook(&decl.base, key, false).is_some()
                || decl
                    .interfaces
                    .iter()
                    .any(|base| self.parent_hook(base, key, false).is_some());
            if !matches {
                let message = format!("{}::${}::{}() has #[\\Override] attribute, but no matching parent method exists",
                    decl.declared, key.0, label(key.1));
                return self.composition_error(ctx, source_line.unwrap_or(line), message);
            }
        }
        let explicit = std::mem::take(&mut decl.hook_contract.requirements);
        let mut seen = HashSet::new();
        let mut pending = Vec::new();
        for requirement in explicit.into_iter().chain(
            std::iter::once(&decl.base)
                .chain(&decl.interfaces)
                .filter_map(|name| self.classes.get(&name.to_ascii_lowercase()))
                .flat_map(|base| base.hook_contract.requirements.iter().cloned()),
        ) {
            let key = (requirement.property.clone(), requirement.setter);
            if !seen.insert(key.clone()) {
                continue;
            }
            let readonly = requirement.setter && decl.hook_contract.readonly.contains(&key.0);
            if let Some(hook) = decl.hooks.get(&key) {
                if requirement.by_reference && !hook.ctx.returns_ref {
                    return self.composition_error(
                        ctx,
                        hook.ctx.declaration_line.unwrap_or(line),
                        format!("Declaration of {}::${}::get() must be compatible with & {}::${}::get()",
                            decl.declared, requirement.property, requirement.owner, requirement.property),
                    );
                }
                continue;
            }
            if !readonly
                    && (decl.fields.contains_key(&key.0) || self.parent_field(&decl.base, &key.0))
            {
                continue;
            }
            pending.push(requirement);
        }
        if decl.kind == "class" && !decl.is_abstract && !pending.is_empty() {
            if pending
                .iter()
                .any(|r| r.setter && decl.hook_contract.readonly.contains(&r.property))
            {
                for r in &pending {
                    if r.setter
                        && decl.hook_contract.readonly.contains(&r.property)
                        && self
                            .classes
                            .get(&r.owner.to_ascii_lowercase())
                            .is_some_and(|base| base.kind == "interface")
                    {
                        return self.composition_error(
                            ctx,
                            line,
                            format!(
                                "Set access level of {}::${} must be omitted (as in class {})",
                                decl.declared, r.property, r.owner
                            ),
                        );
                    }
                }
            }
            let methods = pending
                .iter()
                .map(|r| format!("{}::${}::{}", r.owner, r.property, label(r.setter)))
                .collect::<Vec<_>>()
                .join(", ");
            let count = pending.len();
            let noun = if count == 1 { "method" } else { "methods" };
            return self.composition_error(ctx, line, format!(
                "Class {} contains {count} abstract {noun} and must therefore be declared abstract or implement the remaining methods ({methods})",
                decl.declared
            ));
        }
        decl.hook_contract.requirements = pending;
        Ok(())
    }
}
