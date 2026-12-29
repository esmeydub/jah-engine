//! Scoped access to the parent declaration of a hooked property.
use super::*;

fn call(tokens: &Tokens) -> Option<(&str, &str)> {
    if tokens.len() < 6
        || !s(tokens, 0).eq_ignore_ascii_case("parent")
        || s(tokens, 1) != "::"
        || s(tokens, 3) != "::"
        || s(tokens, 5) != "("
    {
        return None;
    }
    let property = &tokens[2];
    let name = if property.s() == "${" {
        match property.body() {
            [number] if number.s().len() == 1 && number.s().as_bytes()[0].is_ascii_digit() => number.s(),
            _ => return None,
        }
    } else if variable_names::indirect(property.s()) {
        return None;
    } else {
        property.s().strip_prefix('$')?
    };
    let method = s(tokens, 4);
    (method.eq_ignore_ascii_case("get") || method.eq_ignore_ascii_case("set"))
        .then_some((name, method))
}

fn invalid_scope(
    class: &str,
    property: &str,
    method: &str,
    hook: Option<(&str, bool)>,
) -> Option<String> {
    if class.is_empty() {
        return Some("Cannot use \"parent\" when no class scope is active".into());
    }
    match hook {
        None => Some(format!(
            "Must not use parent::${property}::{method}() outside a property hook"
        )),
        Some((name, _)) if name != property => Some(format!(
            "Must not use parent::${property}::{method}() in a different property (${name})",
        )),
        Some((_, setter)) if setter != method.eq_ignore_ascii_case("set") => {
            let hook = if setter { "set" } else { "get" };
            Some(format!("Must not use parent::${property}::{method}() in a different property hook ({hook})"))
        }
        _ => None,
    }
}

impl Request {
    pub(super) fn validate_parent_hook_scope(
        &mut self,
        scope: &Context,
        tokens: &Tokens,
        hook: Option<(&str, bool)>,
    ) -> R<()> {
        let mut todo = vec![tokens];
        while let Some(code) = todo.pop() {
            self.work = self
                .work
                .checked_sub(code.len())
                .ok_or("property hook syntax work")?;
            let mut cursor = 0;
            while cursor < code.len() {
                let tail = &code[cursor..];
                if matches!(
                    s(tail, 0),
                    "class" | "trait" | "interface" | "enum" | "function"
                ) {
                    if let Ok(end) = seek(tail, "{") {
                        cursor += end + 1;
                        continue;
                    }
                }
                if let Some((property, method)) = call(tail) {
                    if let Some(message) = invalid_scope(&scope.class, property, method, hook) {
                        return self.composition_error(
                            scope,
                            tail[0].source_line().unwrap_or(1),
                            message,
                        );
                    }
                }
                if !tail[0].body().is_empty() && s(tail, 0) != "[" {
                    todo.push(tail[0].body());
                }
                cursor += 1;
            }
        }
        Ok(())
    }

    pub(super) fn bind_hook_arguments(
        &mut self, arguments: call_arguments::Arguments, parameter: Option<&str>,
    ) -> R<Vec<V>> {
        let call_arguments::Arguments { mut values, named } = arguments;
        for (name, value) in named {
            if parameter != Some(name.as_str()) {
                return self.raise_error(format!("Unknown named parameter ${name}"));
            }
            if !values.is_empty() {
                return self.raise_error(format!("Named parameter ${name} overwrites previous argument"));
            }
            values.push(value);
        }
        Ok(values)
    }

    pub(super) fn parent_property_hook(
        &mut self,
        frame: &Frame,
        name: &str,
        method: &str,
        args: call_arguments::Arguments,
    ) -> R<V> {
        let write = method.eq_ignore_ascii_case("set");
        let hook = (!frame.ctx.property.is_empty()).then(|| {
            (
                frame.ctx.property.as_str(),
                frame.ctx.function.ends_with("::set"),
            )
        });
        if let Some(message) = invalid_scope(&frame.ctx.class, name, method, hook) {
            self.composition_error(&frame.ctx, self.call_trace.current_line(), message)?;
        }
        let Some(V::Object(object)) = frame.vars.get("$this") else {
            return self.raise_error("Using $this when not in object context".into());
        };
        let object = *object;
        let class = self
            .lookup_declared_type(&frame.ctx.class)
            .map_or("", |decl| decl.base.as_str());
        if class.is_empty() {
            return self.raise_error(
                "Cannot use \"parent\" when current class scope has no parent".into(),
            );
        }
        let Some(decl) = self.reflected_property_owner(class, name) else {
            return self.raise_error(format!("Undefined property {class}::${name}"));
        };
        let owner = decl.declared.clone();
        if decl
            .visibility
            .get(name)
            .is_some_and(|level| level == "private")
        {
            return self.raise_error(format!("Cannot access private property {owner}::${name}"));
        }
        let accessor = decl.hooks.get(&(name.into(), write)).cloned();
        let backed = decl.fields.contains_key(name);
        let typed = decl.field_types.contains_key(name);
        let parameter = write.then(|| accessor.as_ref().map_or("value", |hook| {
            hook.parameter.trim_start_matches('$')
        }));
        let args = self.bind_hook_arguments(args, parameter)?;
        if let Some(hook) = accessor {
            return self.run_accessor_arguments(object, &hook, args, false);
        }
        let expected = usize::from(write);
        if args.len() != expected {
            return self.native_exception(
                "ArgumentCountError",
                format!(
                    "{owner}::${name}::{method}() expects exactly {expected} argument{}, {} given",
                    if expected == 1 { "" } else { "s" },
                    args.len(),
                ),
            );
        }
        if !backed {
            let mode = if write { "read-only" } else { "write-only" };
            return self.raise_error(format!("Property {owner}::${name} is {mode}"));
        }
        if let Some(value) = args.into_iter().next() {
            if let Some(cell) = self.property_reference_id(object, name) {
                self.assign_tracked_reference(cell, &value)?;
            } else {
                let value = self.checked_field_value(object, name, value)?;
                self.heap
                    .set_property(object, &bytes(name)?, &value)
                    .map_err(|_| "parent property write")?;
            }
        }
        let value = self
            .heap
            .property(object, name.as_bytes())
            .map_err(|_| "parent property read")?
            .map_or(V::Undefined, V::share);
        if matches!(value, V::Undefined) {
            if typed {
                let actual = self.object_class(&V::Object(object))?;
                let class = self.reflected_property_owner(&actual, name)
                    .map_or_else(|| actual.clone(), |owner| owner.declared.clone());
                return self.raise_error(format!(
                    "Typed property {class}::${name} must not be accessed before initialization"
                ));
            }
            return Ok(V::Null);
        }
        self.dynamic_return(value)
    }
}
