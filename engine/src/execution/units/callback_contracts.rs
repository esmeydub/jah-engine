//! Native callable wrappers share argument binding, visibility and diagnostics
//! with the request's declaration and method tables.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct CallbackParameter<'a> {
    pub(super) function: &'a str,
    pub(super) index: u8,
    pub(super) nullable: bool,
}

pub(super) type CallbackReceiver = Option<(V, String, bool)>;

impl Request {
    pub(super) fn callable_with_name(&mut self, frame: &mut Frame, tokens: &Tokens) -> R<V> {
        let mut operands = parts(tokens);
        let callable = self.eval(frame, operands.next().ok_or("callable value")?)?;
        let syntax_only = yes(&self.eval(frame, operands.next().ok_or("callable syntax flag")?)?)?;
        let target = operands.next().ok_or("callable output name")?;
        let label = match &callable {
            V::Bytes(_) => Some(string(&callable)?),
            V::Object(_) if self.callable(&callable) => {
                Some(format!("{}::__invoke", self.object_class(&callable)?))
            }
            V::Array(array) if array.len() == 2 => {
                match (array.get(&Key::int(0)), array.get(&Key::int(1))) {
                    (Some(receiver @ (V::Bytes(_) | V::Object(_))), Some(method @ V::Bytes(_))) => {
                        Some(format!("{}::{}", self.object_class(receiver)?, string(method)?))
                    }
                    _ => None,
                }
            }
            _ => None,
        };
        let valid = if syntax_only { label.is_some() } else { self.callable(&callable) };
        let label = label.map_or_else(|| text(""), |name| text(&name))?;
        self.assign(frame, target, label)?;
        Ok(V::Bool(valid))
    }

    pub(super) fn callback_expression(
        &mut self,
        frame: &mut Frame,
        tokens: &Tokens,
        line: Option<u32>,
    ) -> R<V> {
        let mut parts = parts(tokens);
        let first = parts.next().ok_or("callback argument required")?;
        let first = if s(first, 1) == ":" && s(first, 0) == "callback" {
            &first[2..]
        } else {
            first
        };
        let callback = self.eval(frame, first)?;
        // call_user_func forwards names while evaluating each operand by value.
        let tail = tokens
            .iter()
            .position(|token| token.s() == ",")
            .map_or(&[][..], |index| &tokens[index + 1..]);
        let args = self.forward_callback_arguments(frame, &callback, tail)?;
        self.callback_invoke(frame, &callback, args, line, "call_user_func")
    }

    pub(super) fn callback_invoke(
        &mut self,
        caller: &Frame,
        callback: &V,
        args: call_arguments::Arguments,
        line: Option<u32>,
        builtin: &str,
    ) -> R<V> {
        let parameter = CallbackParameter { function: builtin, index: 1, nullable: false };
        let receiver = self.validate_callback(caller, callback, parameter, line)?;
        self.invoke_validated_callback(caller, callback, args, line, builtin, &receiver)
    }

    pub(super) fn invoke_validated_callback(
        &mut self,
        caller: &Frame,
        callback: &V,
        args: call_arguments::Arguments,
        line: Option<u32>,
        builtin: &str,
        receiver: &CallbackReceiver,
    ) -> R<V> {
        if let Some(function) = self.callback_function(callback)? {
            let label = if matches!(callback, V::Array(_)) && self.is_closure_callback(callback) {
                "Closure::__invoke".into()
            } else if function.ctx.class.is_empty() || function.ctx.function.ends_with("{closure}")
            {
                self.call_trace.callable_display_name(&function.ctx)
            } else {
                function.ctx.method.clone()
            };
            let slots = function.params.slots();
            for (index, value) in args.values.iter().enumerate() {
                let parameter = slots
                    .get(index)
                    .or_else(|| slots.last().filter(|slot| slot.variadic));
                if let Some(parameter) = parameter.filter(|slot| slot.by_reference) {
                    if !matches!(value, V::Undefined | V::Reference(_)) {
                        let name = parameter
                            .name
                            .map_or("?", |index| function.params[index].s());
                        self.unit_warning(caller, line, &format!(
                            "{label}(): Argument #{} ({name}) must be passed by reference, value given",
                            index + 1,
                        ))?;
                    }
                }
            }
            if let Some(variadic) = slots
                .last()
                .filter(|slot| slot.variadic && slot.by_reference)
            {
                let parameter = variadic
                    .name
                    .map_or("?", |index| function.params[index].s());
                for (index, (_, value)) in args.named.iter().enumerate() {
                    if !matches!(value, V::Reference(_)) {
                        self.unit_warning(caller, line, &format!(
                            "{label}(): Argument #{} ({parameter}) must be passed by reference, value given",
                            args.values.len().max(slots.len().saturating_sub(1)) + index + 1,
                        ))?;
                    }
                }
            }
        }
        let sort = matches!(callback, V::Bytes(_)).then(|| string(callback)).transpose()?
            .map(|name| name.to_ascii_lowercase())
            .filter(|name| super::array_sort::is_sort(name)
                && self.function_at(&Context::default(), name).is_none());
        let result = if let Some(sort) = sort {
            self.sort_array_indirect(caller, &sort, args.values, line)
        } else if self.native_named_callback(callback) {
            // The internal forwarding call uses weak native argument coercion.
            let mut internal = Frame::default();
            internal.ctx.file = caller.ctx.file.clone();
            internal.suppression = caller.suppression;
            self.invoke_named_native(&internal, &string(callback)?, args, line)
        } else if let Some((target, method, forwards)) = receiver {
            let forwards = *forwards || builtin == "forward_static_call"
                && matches!(target, V::Bytes(_))
                && self.object_class(target).is_ok_and(|class| self.is_a(&caller.ctx.called, &class));
            self.dispatch_bound(
                caller, target, method, args, forwards, None, None, line, false,
            )
        } else {
            self.invoke_bound(callback, args, false)
        }?;
        self.dynamic_return(result)
    }

    pub(super) fn native_array_slice(&mut self, frame: &Frame, mut args: Vec<V>) -> R<V> {
        if !(2..=4).contains(&args.len()) {
            return self.native_exception(
                "ArgumentCountError",
                format!(
                    "array_slice() expects {} arguments, {} given",
                    if args.len() < 2 {
                        "at least 2"
                    } else {
                        "at most 4"
                    },
                    args.len(),
                ),
            );
        }
        if !matches!(args[0], V::Array(_)) {
            let actual = self.value_type(&args[0])?;
            return self.native_exception(
                "TypeError",
                format!(
                    "array_slice(): Argument #1 ($array) must be of type array, {actual} given",
                ),
            );
        }
        let strict = self.call_trace.scope_strict(&frame.ctx);
        for (index, parameter, signature) in [(1, "offset", "int"), (2, "length", "?int")] {
            let Some(value) = args.get_mut(index) else {
                break;
            };
            if matches!(value, V::Int(_)) || (index == 2 && matches!(value, V::Null)) {
                continue;
            }
            if !strict {
                if let Ok(integer) = super::super::integer_coercion::parameter(value, OUTPUT_LIMIT)
                {
                    *value = V::Int(integer);
                    continue;
                }
            }
            let actual = self.value_type(value)?;
            return self.native_exception("TypeError",format!(
                "array_slice(): Argument #{} (${parameter}) must be of type {signature}, {actual} given", index + 1,
            ));
        }
        super::super::sequence::apply(
            super::super::Sequence::Slice,
            &args,
            self.mode,
            OUTPUT_LIMIT,
            &mut self.work,
            &self.heap,
        )
        .map(|(array, _)| array)
        .map_err(|error| format!("array_slice {error:?}"))
    }

    fn is_closure_callback(&self, callback: &V) -> bool {
        matches!(callback, V::Array(array) if array.get(&Key::int(0)).is_some_and(|value| self.is_closure(value)))
    }

    pub(super) fn validate_callback(
        &mut self,
        caller: &Frame,
        callback: &V,
        parameter: CallbackParameter<'_>,
        line: Option<u32>,
    ) -> R<CallbackReceiver> {
        let (mut target, mut method) = match callback {
            V::Array(array) => {
                if array.len() != 2 {
                    return self
                        .invalid_callback(parameter, "array callback must have exactly two members");
                }
                let Some(target) = array
                    .get(&Key::int(0))
                    .filter(|value| matches!(value, V::Bytes(_) | V::Object(_)))
                else {
                    return self.invalid_callback(
                        parameter,
                        "first array member is not a valid class name or object",
                    );
                };
                let Some(method @ V::Bytes(_)) = array.get(&Key::int(1)) else {
                    return self
                        .invalid_callback(parameter, "second array member is not a valid method");
                };
                (target.share(), string(method)?)
            }
            V::Bytes(_) => {
                let name = string(callback)?;
                if let Some((class, method)) = name.rsplit_once("::") {
                    (text(class)?, method.into())
                } else {
                    if !self.has_function(&name.trim_start_matches('\\').to_ascii_lowercase()) {
                        return self.invalid_callback(
                            parameter,
                            &format!("function \"{name}\" not found or invalid function name"),
                        );
                    }
                    return Ok(None);
                }
            }
            V::Object(_) if self.callable(callback) => return Ok(None),
            _ => return self.invalid_callback(parameter, "no array or string given"),
        };
        let raw_class = self.object_class(&target)?;
        let scope = raw_class.to_ascii_lowercase();
        let forwards =
            matches!(scope.as_str(), "self" | "parent" | "static") && matches!(target, V::Bytes(_));
        if forwards {
            let subject = self.callback_scope_class(caller, &caller.ctx.class, &scope)?;
            self.unit_deprecation_at(
                caller,
                line,
                &format!("Use of \"{scope}\" in callables is deprecated"),
            )?;
            target = text(&subject)?;
        } else if let Some((qualifier, name)) = method.split_once("::") {
            let qualifier = qualifier.to_ascii_lowercase();
            if matches!(qualifier.as_str(), "self" | "parent" | "static") {
                let subject = self.callback_scope_class(caller, &raw_class, &qualifier)?;
                let description = format!("{}::{name}", qualifier);
                self.unit_deprecation_at(
                    caller,
                    line,
                    &format!(
                        "Callables of the form [\"{raw_class}\", \"{description}\"] are deprecated",
                    ),
                )?;
                target = text(&subject)?;
                method = name.into();
            }
        }
        let class = self.object_class(&target)?;
        if !self.known(&class) && !class.is_empty() {
            self.link_pending_class(&class)?;
            self.autoload(&class)?;
        }
        if !self.known(&class) {
            return self.invalid_callback(parameter, &format!("class \"{class}\" not found"));
        }
        if self.is_closure(&target) && method.eq_ignore_ascii_case("__invoke") {
            return Ok(None);
        }
        let lexical = if matches!(target,V::Object(_)) {
            self.lexical_private_method(&caller.ctx, &class, &method)
        } else { None };
        if let Some(function) = lexical.or_else(|| self.method(&class, &method)) {
            let scope = &caller.ctx.class;
            let visible = function.visibility == "public"
                || scope.eq_ignore_ascii_case(&function.ctx.class)
                || function.visibility == "protected"
                    && !scope.is_empty()
                    && (self.is_a(scope, &function.ctx.class)
                        || self.is_a(&function.ctx.class, scope));
            if !visible {
                return self.invalid_callback(
                    parameter,
                    &format!(
                        "cannot access {} method {class}::{method}()",
                        function.visibility
                    ),
                );
            }
            if matches!(&target, V::Bytes(_)) && !function.ctx.static_function {
                return self.invalid_callback(
                    parameter,
                    &format!("non-static method {class}::{method}() cannot be called statically"),
                );
            }
        } else {
            let magic = if matches!(&target, V::Object(_)) {
                "__call"
            } else {
                "__callStatic"
            };
            if self.classes.contains_key(&class.to_ascii_lowercase())
                && self.method(&class, magic).is_none()
            {
                return self.invalid_callback(
                    parameter,
                    &format!("class {class} does not have a method \"{method}\""),
                );
            }
        }
        Ok(Some((target, method, forwards)))
    }

    fn callback_scope_class(&mut self, caller: &Frame, class: &str, qualifier: &str) -> R<String> {
        match qualifier {
            "self" if !class.is_empty() => Ok(class.into()),
            "static" if !caller.ctx.called.is_empty() => Ok(caller.ctx.called.clone()),
            "parent" => match self.lookup_declared_type(class) {
                Some(decl) if !decl.base.is_empty() => Ok(decl.base.clone()),
                _ => self.raise_error(
                    "Cannot access parent:: when current class scope has no parent".into(),
                ),
            },
            _ => self.raise_error(format!(
                "Cannot access {qualifier}:: when no class scope is active"
            )),
        }
    }

    fn invalid_callback<T>(&mut self, parameter: CallbackParameter<'_>, reason: &str) -> R<T> {
        let CallbackParameter { function, index, nullable } = parameter;
        let alternative = if nullable { " or null" } else { "" };
        self.native_exception("TypeError", format!(
            "{function}(): Argument #{index} ($callback) must be a valid callback{alternative}, {reason}",
        ))
    }
}
