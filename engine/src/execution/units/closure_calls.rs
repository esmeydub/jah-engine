//! Invocation and binding of Closure objects. A temporary binding copies
//! lexical metadata and shares reference captures without rewriting the source.
use super::*;
use crate::{execution::diagnostics, ini::Settings};

impl Request {
    pub(super) fn closure_dispatch(
        &mut self,
        caller: &Frame,
        target: &V,
        method: &str,
        args: &[V],
        line: Option<u32>,
        capture_return_reference: bool,
    ) -> Option<R<V>> {
        if method.eq_ignore_ascii_case("fromCallable") {
            return Some(self.closure_from_callable(caller, args));
        }
        if method.eq_ignore_ascii_case("bind") {
            let Some(V::Object(id)) = args.first() else {
                return Some(Err("closure binding requires a Closure".into()));
            };
            return Some(self.bind_closure(caller, *id, &args[1..], line, "Closure::bind"));
        }
        let V::Object(id) = target else {
            return None;
        };
        let method = method.to_ascii_lowercase();
        match method.as_str() {
            "__invoke" if self.is_closure(target) => Some(self.invoke_result(
                target,
                args.iter().map(V::share).collect(),
                capture_return_reference,
            )),
            "bindto" => Some(self.bind_closure(caller, *id, args, line, "Closure::bindTo")),
            "call" => Some(self.call_closure(caller, *id, args, line)),
            _ => None,
        }
    }

    pub(super) fn closure_from_function(&mut self, function: Rc<Function>) -> R<V> {
        let mut scope = function.ctx.clone();
        scope.function_closure = true;
        self.closure(rebound(&function, scope, None))
    }

    pub(super) fn closure_from_callable(&mut self, caller: &Frame, args: &[V]) -> R<V> {
        let callback = args.first().ok_or("callable required")?;
        if self.is_closure(callback) {
            return Ok(callback.share());
        }
        if callback_contracts::uses_explicit_scope(callback) {
            return self.scoped_method_closure(caller, callback);
        }
        let pair;
        let callback = if matches!(callback, V::Bytes(_)) {
            let name = string(callback)?;
            if let Some((class,method)) = name.rsplit_once("::") {
                pair = self.list(&[text(class)?,text(method)?])?;
                &pair
            } else {
                callback
            }
        } else {
            callback
        };
        if matches!(callback, V::Bytes(_)) {
            let name = string(callback)?;
            let mut key = name.trim_start_matches('\\').to_owned();
            key.make_ascii_lowercase();
            if let Some(function) = self.functions.get(&key).cloned() {
                return self.closure_from_function(function);
            }
            if self.has_function(&key) {
                let id = self.reflect("Closure", &[])?;
                self.named_callbacks.insert(id, (caller.ctx.clone(), name));
                return Ok(V::Object(id));
            }
            return self.native_exception("TypeError", format!(
                "Failed to create closure from callable: function \"{name}\" not found or invalid function name",
            ));
        }
        let (target, method) = if let V::Array(array) = callback {
            (
                array.get(&Key::int(0)).ok_or("missing receiver")?,
                string(array.get(&Key::int(1)).ok_or("missing name")?)?,
            )
        } else {
            (callback, "__invoke".into())
        };
        if method.eq_ignore_ascii_case("__invoke") && self.is_closure(target) {
            return Ok(target.share());
        }
        let called = self.object_class(target)?;
        if !self.known(&called) && !self.link_pending_class(&called)? {
            self.autoload(&called)?;
        }
        if !self.known(&called) {
            return self.native_exception("TypeError", format!(
                "Failed to create closure from callable: class \"{called}\" not found",
            ));
        }
        let method_function = if matches!(target, V::Object(_)) {
            self.lexical_private_method(&caller.ctx, &called, &method)
        } else {
            None
        }.or_else(|| self.method(&called, &method));
        let Some(function) = method_function else {
            let hook = if matches!(target, V::Object(_)) { "__call" } else { "__callStatic" };
            if self.method(&called, hook).is_some_and(|function| function.visibility == "public") {
                return self.magic_method_closure(caller, target, called, method);
            }
            return self.native_exception("TypeError", format!(
                "Failed to create closure from callable: class {called} does not have a method \"{method}\"",
            ));
        };
        if !self.method_visible(&caller.ctx.class, &function) {
            return self.native_exception("TypeError", format!(
                "Failed to create closure from callable: cannot access {} method {called}::{method}()", function.visibility,
            ));
        }
        let receiver = match target {
            V::Object(id) if !function.ctx.static_function => Some(*id),
            _ if function.ctx.static_function => None,
            _ => {
                return self.native_exception("TypeError", format!(
                    "Failed to create closure from callable: non-static method {called}::{method}() cannot be called statically",
                ))
            }
        };
        self.closure_from_method(function, called, receiver)
    }

    pub(super) fn closure_from_method(
        &mut self, function: Rc<Function>, called: String, receiver: Option<ObjectId>,
    ) -> R<V> {
        let mut ctx = function.ctx.clone();
        ctx.method_closure = true;
        ctx.called = called;
        self.closure(rebound(&function, ctx, receiver))
    }

    pub(super) fn is_closure(&self, value: &V) -> bool {
        matches!(value, V::Object(id) if self.closures.contains_key(id) || self.named_callbacks.contains_key(id) || self.trampolines.contains_key(id))
    }

    fn bind_closure(
        &mut self,
        caller: &Frame,
        id: ObjectId,
        args: &[V],
        line: Option<u32>,
        operation: &str,
    ) -> R<V> {
        if self.trampolines.contains_key(&id) {
            return self.bind_magic_closure(caller, id, args, line);
        }
        let original = self.closures.get(&id).cloned().ok_or("missing closure")?;
        let receiver = match args.first() {
            Some(V::Object(id)) => Some(*id),
            Some(V::Null) => None,
            Some(other) => {
                return self.closure_type_error(operation, "$newThis", 1, "object|null", other)
            }
            None => return Err(format!("{operation}(): missing receiver")),
        };
        let mut scope = match args.get(1) {
            Some(V::Object(id)) => self.object_class(&V::Object(*id))?,
            Some(V::Null) => String::new(),
            Some(V::Bytes(_)) => string(&args[1])?,
            Some(other) => {
                return self.closure_type_error(
                    operation,
                    "$newScope",
                    2,
                    "object|string|null",
                    other,
                )
            }
            None => "static".into(),
        };
        if scope == "static" {
            scope = original.ctx.class.clone();
        } else if !scope.is_empty() {
            self.autoload(&scope)?;
            if let Some(class) = self.classes.get(&scope.to_ascii_lowercase()) {
                scope = class.declared.clone();
            } else {
                let problem = if self.known(&scope) {
                    "scope of internal class"
                } else {
                    "scope of class"
                };
                return self.closure_warning(
                    caller,
                    line,
                    &format!("Cannot bind closure to {problem} {scope}"),
                );
            }
        }
        if scope != original.ctx.class
            && (original.ctx.method_closure || original.ctx.function_closure)
        {
            let kind = if original.ctx.method_closure {
                "method"
            } else {
                "function"
            };
            return self.closure_warning(
                caller,
                line,
                &format!("Cannot rebind scope of closure created from {kind}"),
            );
        }
        if let Some(fun) = self.bound_closure(caller, &original, receiver, scope, line)? {
            return self.closure(fun);
        }
        Ok(V::Null)
    }

    fn call_closure(
        &mut self,
        caller: &Frame,
        id: ObjectId,
        args: &[V],
        line: Option<u32>,
    ) -> R<V> {
        self.call_closure_bound(caller, id, args.iter().map(V::share).collect::<Vec<_>>().into(), line)
    }

    pub(super) fn call_closure_bound(
        &mut self,
        caller: &Frame,
        id: ObjectId,
        mut args: call_arguments::Arguments,
        line: Option<u32>,
    ) -> R<V> {
        if self.named_callbacks.contains_key(&id) {
            return self.closure_warning(caller,line,"Cannot rebind scope of closure created from function");
        }
        if self.trampolines.contains_key(&id) {
            if args.values.is_empty() {
                return Err("Closure::call(): missing receiver".into());
            }
            let requested = args.values.remove(0);
            let bound = self.bind_magic_closure(caller, id, &[requested], line)?;
            if matches!(bound,V::Object(_)) {
                return self.invoke_bound(&bound,args,false);
            }
            return Ok(bound);
        }
        let original = self.closures.get(&id).cloned().ok_or("missing closure")?;
        let first = if args.values.is_empty() {
            let Some(index) = args.named.iter().position(|(name, _)| name == "newThis") else {
                return Err("Closure::call(): missing receiver".into());
            };
            args.named.remove(index).1
        } else {
            args.values.remove(0)
        };
        let first = &first;
        let V::Object(receiver) = first else {
            return self.closure_type_error("Closure::call", "$newThis", 1, "object", first);
        };
        if original.ctx.function_closure {
            return self.closure_warning(
                caller,
                line,
                "Cannot rebind scope of closure created from function",
            );
        }
        let scope = self.object_class(first)?;
        if !self.classes.contains_key(&scope.to_ascii_lowercase()) {
            return self.closure_warning(
                caller,
                line,
                &format!("Cannot bind closure to scope of internal class {scope}"),
            );
        }
        let Some(rebound) = self.bound_closure(caller, &original, Some(*receiver), scope, line)?
        else {
            return Ok(V::Null);
        };
        let args = self.bind_forwarded_values(&V::Object(id), args)?;
        let result = self.call_bound(rebound, "", None, args, false)?;
        self.dynamic_return(result)
    }

    fn bound_closure(
        &mut self,
        caller: &Frame,
        function: &Function,
        receiver: Option<ObjectId>,
        mut scope: String,
        line: Option<u32>,
    ) -> R<Option<Rc<Function>>> {
        let object_class = receiver.and_then(|id| self.objects.get(&id)).cloned();
        let warning = if receiver.is_some() && function.ctx.static_function {
            Some("Cannot bind an instance to a static closure".to_string())
        } else if let Some(class) = object_class
            .as_ref()
            .filter(|_| function.ctx.method_closure)
        {
            (!self.is_a(class, &function.ctx.class)).then(|| {
                format!(
                    "Cannot bind method {}() to object of class {class}",
                    function.ctx.method
                )
            })
        } else if receiver.is_none() && function.ctx.method_closure && !function.ctx.static_function
        {
            Some("Cannot unbind $this of method".into())
        } else if receiver.is_none()
            && function.captures.contains_key("$this")
            && uses_this(&function.body.code)
        {
            Some("Cannot unbind $this of closure using $this".into())
        } else {
            None
        };
        if let Some(warning) = warning {
            self.closure_warning(caller, line, &warning)?;
            return Ok(None);
        }
        if function.ctx.method_closure {
            scope = function.ctx.class.clone();
        } else if scope.is_empty() && receiver.is_some() {
            scope = "Closure".into();
        }
        let mut context = function.ctx.clone();
        context.called = object_class.unwrap_or_else(|| scope.clone());
        context.class = scope;
        Ok(Some(rebound(function, context, receiver)))
    }

    pub(super) fn closure_warning(&mut self, caller: &Frame, line: Option<u32>, message: &str) -> R<V> {
        if let Some(line) =
            line.filter(|_| caller.suppression == 0 && self.settings.displays(Settings::E_WARNING))
        {
            diagnostics::render_at(
                &mut self.output,
                OUTPUT_LIMIT,
                caller.ctx.file.as_os_str().as_encoded_bytes(),
                line,
                b"\nWarning: ",
                &[message.as_bytes()],
            )
            .map_err(|_| "warning limit")?;
        }
        Ok(V::Null)
    }

    fn closure_type_error(
        &mut self,
        operation: &str,
        argument: &str,
        number: usize,
        expected: &str,
        actual: &V,
    ) -> R<V> {
        let kind = match actual {
            V::Bytes(_) => "string",
            other => other.kind(),
        };
        let message = format!("{operation}(): Argument #{number} ({argument}) must be of type {expected}, {kind} given");
        self.thrown = Some(self.new_object("TypeError", vec![text(&message)?])?);
        Err(message)
    }

    pub(super) fn dynamic_return(&self, result: V) -> R<V> {
        if matches!(result, V::Reference(_)) {
            return Ok(self
                .heap
                .dereference(&result)
                .map_err(|_| "return reference")?
                .share());
        }
        Ok(result)
    }
}

fn uses_this(tokens: &Tokens) -> bool {
    tokens
        .iter()
        .any(|token| token.s() == "$this" || uses_this(token.body()))
}

fn rebound(original: &Function, ctx: Context, receiver: Option<ObjectId>) -> Rc<Function> {
    let mut captures: Vars = original
        .captures
        .iter()
        .filter(|(name, _)| name.as_str() != "$this")
        .map(|(name, value)| (name.clone(), value.share()))
        .collect();
    if let Some(receiver) = receiver {
        captures.insert("$this".into(), V::Object(receiver));
    }
    Rc::new(Function {
        contract: None,
        ctx,
        captures,
        attributes: original.attributes.clone(),
        typed: original.typed,
        result_contract: original.result_contract.clone(),
        params: original.params.clone(),
        body: original.body.clone(),
        visibility: "public".into(),
    })
}
