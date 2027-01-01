//! Nested calls that can suspend own a separate callback frame. They return to
//! the same statement continuation after the innermost fiber resumes.
use super::*;

pub(super) struct Pending {
    pub(super) execution: generators::Generator,
    pub(super) target: fibers::Delivery,
    context: Context,
    caller: Option<call_trace::Site>,
    named: Vec<(String, V)>,
    result: Option<Rc<call_types::ResultContract>>,
    reporting: Option<DeferredSilence>,
}

struct DeferredSilence {
    original: i32,
    masked: i32,
    current: i32,
}

impl DeferredSilence {
    fn new(original: i32) -> Self {
        let masked = super::diagnostic_events::silenced_report(original);
        Self { original, masked, current: masked }
    }

    fn run<T>(&mut self, request: &mut Request, action: impl FnOnce(&mut Request) -> R<T>) -> R<T> {
        let previous = request.settings.error_reporting;
        let silence = request.silence_base;
        if silence.is_none() {
            request.silence_base = Some((self.original, self.masked));
        }
        request.settings.error_reporting = self.current;
        let result = action(request);
        self.current = request.settings.error_reporting;
        request.settings.error_reporting = previous;
        request.silence_base = silence;
        result
    }

    fn finish(self, request: &mut Request) {
        if self.current != self.masked {
            request.settings.error_reporting = self.current;
        }
    }
}

impl Pending {
    pub(super) fn roots<'a>(&'a self, values: &mut Vec<&'a V>) {
        self.execution.roots(values);
        self.target.roots(values);
        values.extend(self.named.iter().map(|(_, value)| value));
    }
}

impl Request {
    pub(super) fn reaches_suspend(
        &self,
        scope: &Context,
        code: &Tokens,
        visited: &mut HashSet<String>,
    ) -> bool {
        if visited.len() >= 32 {
            return false;
        }
        for (index, token) in code.iter().enumerate() {
            if token.s().eq_ignore_ascii_case("suspend")
                && s(code, index.wrapping_sub(1)) == "::"
                && s(code, index.wrapping_sub(2))
                    .trim_start_matches('\\')
                    .eq_ignore_ascii_case("Fiber")
            {
                return true;
            }
            if s(code, index + 1) == "("
                && !matches!(
                    s(code, index.wrapping_sub(1)),
                    "function" | "->" | "?->" | "::"
                )
            {
                if let Some(function) = self.function_at(scope, token.s()) {
                    if visited.insert(function.ctx.function.clone())
                        && !function.body.is_generator()
                        && self.reaches_suspend(&function.ctx, &function.body.code, visited)
                    {
                        return true;
                    }
                }
            }
            if !token.body().is_empty() && self.reaches_suspend(scope, token.body(), visited) {
                return true;
            }
        }
        false
    }

    pub(super) fn nested_fiber_call(
        &mut self,
        frame: &mut Frame,
        statement: &Tokens,
    ) -> R<Option<Pending>> {
        let (mut expression, target) = fibers::delivery(statement);
        let mut silenced = false;
        loop {
            match expression {
                [group] if group.s() == "(" => expression = group.body(),
                [operator, rest @ ..] if operator.s() == "@" => {
                    expression = rest;
                    silenced = true;
                }
                _ => break,
            }
        }
        let (function, called, receiver, args) = match expression {
            [name, args] if args.s() == "(" && name.s().starts_with('$') => {
                let Some(value) = frame
                    .vars
                    .get(name.s())
                    .and_then(|value| self.heap.dereference(value).ok())
                else {
                    return Ok(None);
                };
                let V::Object(id) = value else {
                    return Ok(None);
                };
                let Some(fun) = self.closures.get(id).cloned() else {
                    return Ok(None);
                };
                let receiver = fun.captures.get("$this").and_then(receiver);
                (fun, String::new(), receiver, args)
            }
            [name, args] if args.s() == "(" => {
                let Some(fun) = self.function_at(&frame.ctx, name.s()) else {
                    return Ok(None);
                };
                (fun, String::new(), None, args)
            }
            [object, member, name, args]
                if member.s() == "->"
                    && args.s() == "("
                    && object.s().starts_with('$')
                    && !name.s().starts_with('$')
                    && name.s() != "{" =>
            {
                let Some(value) = frame
                    .vars
                    .get(object.s())
                    .and_then(|value| self.heap.dereference(value).ok())
                else {
                    return Ok(None);
                };
                let V::Object(id) = value else {
                    return Ok(None);
                };
                if self.lazy_objects.contains_key(id) {
                    return Ok(None);
                }
                let Some(class) = self.objects.get(id) else {
                    return Ok(None);
                };
                let Some(fun) = self.method(class, name.s()) else {
                    return Ok(None);
                };
                if fun.visibility != "public" || fun.ctx.static_function {
                    return Ok(None);
                }
                (fun, class.clone(), Some(*id), args)
            }
            _ => return Ok(None),
        };
        if function.body.is_generator()
            || !self.reaches_suspend(&function.ctx, &function.body.code, &mut HashSet::new())
        {
            return Ok(None);
        }

        let mut reporting = silenced.then(|| DeferredSilence::new(self.settings.error_reporting));
        let arguments = match &mut reporting {
            Some(report) => report.run(self, |request| request.arguments_for(frame, args.body(), Some(&function))),
            None => self.arguments_for(frame, args.body(), Some(&function)),
        };
        let arguments = match arguments {
            Ok(arguments) => arguments,
            Err(error) => {
                if let Some(report) = reporting { report.finish(self); }
                return Err(error);
            }
        };
        self.prepare_fiber_function(function, &called, receiver, arguments, target, reporting).map(Some)
    }

    pub(super) fn prepared_named_fiber_call(
        &mut self, function: Rc<Function>, arguments: call_arguments::Arguments, delivery: fibers::Delivery,
    ) -> R<Pending> {
        self.prepare_fiber_function(function, "", None, arguments, delivery, None)
    }

    pub(super) fn prepared_method_fiber_call(
        &mut self, function: Rc<Function>, class: &str, object: ObjectId,
    ) -> R<Pending> {
        self.prepare_fiber_function(
            function, class, Some(object), call_arguments::Arguments::default(),
            fibers::Delivery::Discard, None,
        )
    }

    fn prepare_fiber_function(
        &mut self, function: Rc<Function>, called: &str, receiver: Option<ObjectId>,
        arguments: call_arguments::Arguments, target: fibers::Delivery, mut reporting: Option<DeferredSilence>,
    ) -> R<Pending> {
        let values: Rc<[V]> = arguments.values.into();
        let caller = self.call_trace.site;
        let visible = self.trace_arguments(&function, &values)?;
        let named_trace = self.trace_named_arguments(&function, &arguments.named)?;
        self.call_trace
            .enter(&function.ctx, receiver, visible.clone())?;
        let prepare = |request: &mut Self| request.prepare_call_frame(
            &function, called, receiver, values, &arguments.named, false,
        );
        let prepared = match &mut reporting {
            Some(report) => report.run(self, prepare),
            None => prepare(self),
        };
        self.call_trace.leave();
        self.call_trace.site = caller;
        let frame = match prepared {
            Ok(frame) => frame,
            Err(error) => {
                if let Some(report) = reporting { report.finish(self); }
                return Err(error);
            }
        };
        Ok(Pending {
            context: frame.ctx.clone(),
            caller,
            target,
            named: named_trace,
            result: function.result_contract.clone(),
            reporting,
            execution: generators::Generator::fiber(frame, function.body.code.clone(), visible),
        })
    }

    pub(super) fn unwind_fiber_call(&mut self, call: &mut Pending, exception: V) -> R<()> {
        self.with_fiber_frame(call, |request, continuation| {
            request.gen_catch(continuation, exception)
        })
    }

    pub(super) fn close_fiber_call(&mut self, call: &mut Pending) -> R<()> {
        let result = self.with_fiber_frame(call, |request, continuation| {
            request.gen_return(continuation, V::Null)
        });
        if let Some(report) = call.reporting.take() { report.finish(self); }
        result
    }

    pub(super) fn run_fiber_call(&mut self, call: &mut Pending, sent: Option<V>) -> R<Option<V>> {
        let contract = call.result.clone();
        let context = call.context.clone();
        let result = self.with_fiber_frame(call, |request, child| {
            request.resume(child, sent)?;
            if let Some(value) = child.result.take() {
                if let Some(contract) = &contract {
                    let returned = if child.implicit_result {
                        None
                    } else {
                        Some(value)
                    };
                    return request.check_result(&context, contract, returned).map(Some);
                }
                return Ok(Some(value));
            }
            Ok(None)
        });
        if !matches!(result, Ok(None)) {
            if let Some(report) = call.reporting.take() { report.finish(self); }
        }
        result
    }

    fn with_fiber_frame<T>(
        &mut self,
        call: &mut Pending,
        run: impl FnOnce(&mut Self, &mut generators::Generator) -> R<T>,
    ) -> R<T> {
        let saved = self.call_trace.site;
        self.call_trace.site = call.caller;
        let args = call
            .execution
            .fiber_trace_args
            .as_ref()
            .ok_or("nested fiber arguments")?
            .clone();
        let receiver = call.execution.frame.vars.get("$this").and_then(receiver);
        let named = call
            .named
            .iter()
            .map(|(name, value)| (name.clone(), value.share()))
            .collect();
        let entered = self
            .call_trace
            .enter_named(&call.context, receiver, args, named);
        let result = match entered {
            Ok(()) => {
                let continuation = &mut call.execution;
                let result = match &mut call.reporting {
                    Some(report) => report.run(self, |request| run(request, continuation)),
                    None => run(self, continuation),
                };
                self.call_trace.leave();
                result
            }
            Err(error) => Err(error),
        };
        self.call_trace.site = saved;
        result
    }
}

pub(super) fn receiver(value: &V) -> Option<ObjectId> {
    match value {
        V::Object(id) => Some(*id),
        _ => None,
    }
}
