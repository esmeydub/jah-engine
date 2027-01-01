//! Native callable wrappers share argument binding, visibility and diagnostics
//! with the request's declaration and method tables.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct CallbackParameter<'a> {
    pub(super) function: Option<&'a str>,
    pub(super) index: u8,
    pub(super) nullable: bool,
}

const INVALID_PREDICATE: &str = "unresolved callable predicate";

pub(super) fn uses_explicit_scope(value: &V) -> bool {
    fn relative(name: &str) -> bool {
        ["self", "parent", "static"].iter().any(|scope| name.eq_ignore_ascii_case(scope))
    }
    match value {
        V::Bytes(_) => string(value).is_ok_and(|name| {
            name.split_once("::").is_some_and(|(class, _)| relative(class))
        }),
        V::Array(array) if array.len() == 2 => {
            array.get(&Key::int(0)).and_then(|owner| string(owner).ok()).is_some_and(|name| relative(&name))
                || array.get(&Key::int(1)).and_then(|method| string(method).ok()).is_some_and(|name| name.contains("::"))
        }
        _ => false,
    }
}

pub(super) type CallbackReceiver = Option<MethodCallback>;

pub(super) struct MethodCallback {
    target: V,
    method: String,
    forwards: bool,
    scope_object: Option<ObjectId>,
    uses_magic: bool,
}

impl Request {
    pub(super) fn scoped_callable(&mut self, frame: &Frame, callable: &V, line: Option<u32>) -> R<bool> {
        if !uses_explicit_scope(callable) {
            return Ok(self.callable(callable));
        }
        let verification = CallbackParameter { function: None, index: 0, nullable: false };
        match self.validate_callback(frame, callable, verification, line) {
            Ok(_) => Ok(true),
            Err(error) if error == INVALID_PREDICATE && self.thrown.is_none() => Ok(false),
            Err(error) => Err(error),
        }
    }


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
        let valid = if syntax_only { label.is_some() } else { self.scoped_callable(frame, &callable, None)? };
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
        let parameter = CallbackParameter { function: Some(builtin), index: 1, nullable: false };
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
        let resolved = self.validated_callback_function(caller, callback, receiver)?;
        if let Some(function) = &resolved {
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
            self.invoke_forwarded_native(&internal, &string(callback)?, args, line)
        } else if let Some(receiver) = receiver {
            if let (Some(object), Some(function)) = (receiver.scope_object, resolved) {
                let called = self.object_class(&V::Object(object))?;
                let bound = (!function.ctx.static_function).then_some(object);
                self.call_bound(function, &called, bound, args, false)
            } else {
                let forwards = receiver.forwards || matches!(builtin, "forward_static_call" | "forward_static_call_array")
                    && matches!(receiver.target, V::Bytes(_))
                    && self.object_class(&receiver.target)
                        .is_ok_and(|class| self.is_a(&caller.ctx.called, &class));
                self.dispatch_bound(
                    caller, &receiver.target, &receiver.method, args, forwards,
                    None, None, line, false,
                )
            }
        } else {
            self.invoke_bound(callback, args, false)
        }?;
        self.dynamic_return(result)
    }

    pub(super) fn callback_array(
        &mut self, caller: &Frame, callback: &V, values: &V, line: Option<u32>, builtin: &str,
    ) -> R<V> {
        let parameter = CallbackParameter { function: Some(builtin), index: 1, nullable: false };
        let receiver = self.validate_callback(caller, callback, parameter, line)?;
        let function = self.validated_callback_function(caller, callback, &receiver)?;
        let magic = receiver.as_ref().is_some_and(|receiver| receiver.uses_magic);
        let args = self.bind_callback_array(callback, function.as_deref(), values, magic)?;
        if builtin == "forward_static_call_array" && caller.ctx.class.is_empty() {
            return self.raise_error("Cannot call forward_static_call_array() when no class scope is active".into());
        }
        self.invoke_validated_callback(caller, callback, args, line, builtin, &receiver)
    }

    pub(super) fn scoped_method_closure(&mut self, caller: &Frame, callback: &V) -> R<V> {
        let spec = CallbackParameter { function: Some("Closure::fromCallable"), index: 1, nullable: false };
        let receiver = self.validate_callback(caller, callback, spec, None)?;
        let function = self.validated_callback_function(caller, callback, &receiver)?;
        let receiver = receiver.ok_or("scoped method callback")?;
        let class = self.object_class(&receiver.target)?;
        let implicit = if matches!(&receiver.target, V::Bytes(_)) {
            self.compatible_method_receiver(caller, &class)
        } else {
            None
        };
        let object = match &receiver.target {
            V::Object(id) => Some(*id),
            _ => receiver.scope_object.or(implicit),
        };
        if let Some(function) = function {
            let called = if let Some(object) = object {
                self.object_class(&V::Object(object))?
            } else if receiver.forwards {
                caller.ctx.called.clone()
            } else {
                class
            };
            let bound = if function.ctx.static_function { None } else { object };
            return self.closure_from_method(function, called, bound);
        }
        if receiver.uses_magic {
            let target = object.map_or_else(|| receiver.target.share(), V::Object);
            return self.magic_method_closure(caller, &target, class, receiver.method);
        }
        self.invalid_callback(spec, &format!("class {class} does not have a method \"{}\"", receiver.method))
    }

    pub(super) fn deferred_callback_frame(
        &self, caller: &Frame, callback: &V, receiver: &mut CallbackReceiver,
    ) -> R<Frame> {
        let mut frame = Frame { ctx: caller.ctx.clone(), ..Frame::default() };
        let function = self.validated_callback_function(caller, callback, receiver)?;
        if let Some(receiver) = receiver.as_mut().filter(|receiver| matches!(receiver.target, V::Bytes(_))) {
            let class = self.object_class(&receiver.target)?;
            if receiver.scope_object.is_none() {
                if let Some(object) = self.compatible_method_receiver(caller, &class) {
                    if function.is_some_and(|function| function.ctx.static_function) {
                        receiver.forwards = true;
                    } else {
                        frame.vars.insert("$this".into(), V::Object(object));
                    }
                }
            }
        }
        Ok(frame)
    }

    fn validated_callback_function(
        &self,
        caller: &Frame,
        callback: &V,
        receiver: &CallbackReceiver,
    ) -> R<Option<Rc<Function>>> {
        let Some(receiver) = receiver else { return self.callback_function(callback); };
        let class = self.object_class(&receiver.target)?;
        let lexical = if matches!(receiver.target, V::Object(_)) {
            self.lexical_private_method(&caller.ctx, &class, &receiver.method)
        } else {
            None
        };
        Ok(lexical.or_else(|| self.method(&class, &receiver.method)))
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
        let mut scope_object = None;
        if forwards {
            let subject = self.callback_scope_class(&caller.ctx.class, &caller.ctx.called, &scope, parameter)?;
            self.unit_deprecation_at(
                caller,
                line,
                &format!("Use of \"{scope}\" in callables is deprecated"),
            )?;
            target = text(&subject)?;
        } else if let Some((qualifier, name)) = method.split_once("::") {
            let relative = qualifier.to_ascii_lowercase();
            let subject = if matches!(relative.as_str(), "self" | "parent" | "static") {
                self.callback_scope_class(&raw_class, &raw_class, &relative, parameter)?
            } else {
                qualifier.trim_start_matches('\\').to_owned()
            };
            if !self.is_a(&raw_class, &subject) {
                return self.invalid_callback(
                    parameter, &format!("class {raw_class} is not a subclass of {subject}"),
                );
            }
            self.unit_deprecation_at(
                caller, line,
                &format!("Callables of the form [\"{raw_class}\", \"{method}\"] are deprecated"),
            )?;
            if let V::Object(object) = target {
                scope_object = Some(object);
            }
            target = text(&subject)?;
            method = name.into();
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
        let mut uses_magic = false;
        if let Some(function) = lexical.or_else(|| self.method(&class, &method)) {
            if !self.method_visible(&caller.ctx.class, &function) {
                return self.invalid_callback(
                    parameter,
                    &format!(
                        "cannot access {} method {class}::{method}()",
                        function.visibility
                    ),
                );
            }
            if matches!(&target, V::Bytes(_)) && !function.ctx.static_function
                && scope_object.is_none()
                && self.compatible_method_receiver(caller, &class).is_none()
            {
                return self.invalid_callback(
                    parameter,
                    &format!("non-static method {class}::{method}() cannot be called statically"),
                );
            }
        } else {
            let magic = if matches!(&target, V::Object(_))
                || self.compatible_method_receiver(caller, &class).is_some() {
                "__call"
            } else {
                "__callStatic"
            };
            uses_magic = scope_object.is_none() && self.method(&class, magic).is_some();
            if self.lookup_declared_type(&class).is_some() && !uses_magic {
                return self.invalid_callback(
                    parameter,
                    &format!("class {class} does not have a method \"{method}\""),
                );
            }
        }
        Ok(Some(MethodCallback { target, method, forwards, scope_object, uses_magic }))
    }

    fn callback_scope_class(
        &mut self, class: &str, called: &str, qualifier: &str, parameter: CallbackParameter<'_>,
    ) -> R<String> {
        if class.is_empty() {
            return self.invalid_callback(
                parameter, &format!("cannot access \"{qualifier}\" when no class scope is active"),
            );
        }
        match qualifier {
            "self" => Ok(class.into()),
            "static" => Ok(called.into()),
            _ => match self.lookup_declared_type(class) {
                Some(decl) if !decl.base.is_empty() => Ok(decl.base.clone()),
                _ => self.invalid_callback(
                    parameter, "cannot access \"parent\" when current class scope has no parent",
                ),
            },
        }
    }

    fn invalid_callback<T>(&mut self, parameter: CallbackParameter<'_>, reason: &str) -> R<T> {
        let CallbackParameter { function, index, nullable } = parameter;
        let Some(function) = function else { return Err(INVALID_PREDICATE.into()); };
        if function == "Closure::fromCallable" {
            return self.native_exception("TypeError", format!("Failed to create closure from callable: {reason}"));
        }
        let alternative = if nullable { " or null" } else { "" };
        self.native_exception("TypeError", format!(
            "{function}(): Argument #{index} ($callback) must be a valid callback{alternative}, {reason}",
        ))
    }
}
