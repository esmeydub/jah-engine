//! Request-local fibers use the unit continuation stack. Suspension leaves the
//! callback frame and unfinished statements owned by the fiber object.
use super::*;

pub(super) enum State {
    Unstarted(V),
    Running,
    Suspended(generators::Generator),
    Returned(V),
    Failed,
}

impl State {
    pub(super) fn roots<'a>(&'a self, values: &mut Vec<&'a V>) {
        match self {
            Self::Unstarted(callback) | Self::Returned(callback) => values.push(callback),
            Self::Suspended(continuation) => continuation.roots(values),
            Self::Running | Self::Failed => {}
        }
    }

    pub(super) fn needs_close(&self) -> bool {
        matches!(self, Self::Suspended(_))
    }
}

pub(super) enum Delivery {
    Discard,
    Assign(Code),
    Return,
    Echo,
    Operation(&'static str, V, Box<Self>),
    Invoke(String, Option<u32>, Box<Self>),
    Arguments(Box<fiber_arguments::Invocation>, fiber_arguments::Argument),
}

impl Delivery {
    pub(super) fn roots<'a>(&'a self, roots: &mut Vec<&'a V>) {
        match self {
            Self::Operation(_, value, next) => {
                roots.push(value);
                next.roots(roots);
            }
            Self::Invoke(_, _, next) => next.roots(roots),
            Self::Arguments(call, _) => call.roots(roots),
            _ => {}
        }
    }
}

pub(super) fn delivery(stmt: &Tokens) -> (&Tokens, Delivery) {
    match s(stmt, 0) {
        "return" => (&stmt[1..], Delivery::Return),
        "echo" => (&stmt[1..], Delivery::Echo),
        _ => {
            if let Ok(equals) = seek(stmt, "=") {
                (
                    &stmt[equals + 1..],
                    Delivery::Assign(Rc::from(&stmt[..equals])),
                )
            } else {
                (stmt, Delivery::Discard)
            }
        }
    }
}

pub(super) fn split_echo_outputs(statement: &Tokens, semicolon: &T) -> Option<Code> {
    let [keyword, operands @ ..] = statement else { return None };
    if keyword.s() != "echo" || seek(operands, ",").is_err() {
        return None;
    }
    let mut statements = Vec::new();
    for operand in parts(operands) {
        statements.push(keyword.clone());
        statements.extend_from_slice(operand);
        statements.push(semicolon.clone());
    }
    Some(statements.into())
}

impl Request {
    pub(super) fn fiber_object(&mut self, id: ObjectId, args: &[V]) -> R<V> {
        let [callback] = args else {
            return self.native_exception(
                "ArgumentCountError",
                "Fiber::__construct() expects exactly 1 argument".into(),
            );
        };
        if !self.callable(callback) {
            return self.native_exception(
                "TypeError",
                "Fiber::__construct(): Argument #1 ($callback) must be a valid callback".into(),
            );
        }
        self.fibers.insert(id, State::Unstarted(callback.share()));
        Ok(V::Object(id))
    }

    pub(super) fn fiber_static(&mut self, method: &str) -> R<V> {
        if method.eq_ignore_ascii_case("getCurrent") {
            return Ok(self.active_fibers.last().map_or(V::Null, V::share));
        }
        if method.eq_ignore_ascii_case("suspend") {
            if self.closing_fiber != 0 {
                return self.fiber_error("Cannot suspend in a force-closed fiber");
            }
            if self.active_fibers.is_empty() {
                return self.fiber_error("Cannot suspend outside of a fiber");
            }
            return Err("fiber suspension across an unmanaged call frame".into());
        }
        self.raise_error(format!("Call to undefined method Fiber::{method}()"))
    }

    fn fiber_error<T>(&mut self, message: &str) -> R<T> {
        self.native_exception("FiberError", message.to_owned())
    }

    pub(super) fn fiber_method(&mut self, id: ObjectId, method: &str, args: Vec<V>) -> R<V> {
        let state = self.fibers.get(&id).ok_or("fiber state")?;
        let method = method.to_ascii_lowercase();
        match method.as_str() {
            "isstarted" => return Ok(V::Bool(!matches!(state, State::Unstarted(_)))),
            "isrunning" => return Ok(V::Bool(matches!(state, State::Running))),
            "issuspended" => return Ok(V::Bool(matches!(state, State::Suspended(_)))),
            "isterminated" => {
                return Ok(V::Bool(matches!(state, State::Returned(_) | State::Failed)))
            }
            "getreturn" => {
                return match state {
                    State::Returned(value) => Ok(value.share()),
                    State::Unstarted(_) => self.fiber_error(
                        "Cannot get fiber return value: The fiber has not been started",
                    ),
                    State::Failed => self
                        .fiber_error("Cannot get fiber return value: The fiber threw an exception"),
                    _ => self
                        .fiber_error("Cannot get fiber return value: The fiber has not returned"),
                }
            }
            "__construct" => return self.fiber_error("Cannot call constructor twice"),
            "start" if !matches!(state, State::Unstarted(_)) => {
                return self.fiber_error("Cannot start a fiber that has already been started")
            }
            "resume" | "throw" if !state.needs_close() => {
                return self.fiber_error("Cannot resume a fiber that is not suspended")
            }
            "start" | "resume" | "throw" => {}
            _ => return self.raise_error(format!("Call to undefined method Fiber::{method}()")),
        }
        let body = self
            .fibers
            .insert(id, State::Running)
            .ok_or("missing fiber")?;
        let site = self.call_trace.site;
        let mut native = Context::default();
        native.class = "Fiber".into();
        native.function = method.clone();
        let args: Rc<[V]> = Rc::from(args);
        self.call_trace.enter(&native, Some(id), args.clone())?;
        self.active_fibers.push(V::Object(id));
        let activation = self.enter_fiber_diagnostics(id);
        let outcome = self.advance_fiber(body, &method, args);
        self.leave_fiber_diagnostics(id, activation, outcome.as_ref().is_ok_and(|(state, _)| state.needs_close()));
        self.active_fibers.pop();
        self.call_trace.leave();
        self.call_trace.site = site;
        match outcome {
            Ok((state, value)) => {
                self.fibers.insert(id, state);
                Ok(value)
            }
            Err(error) => {
                self.fibers.insert(id, State::Failed);
                Err(error)
            }
        }
    }

    fn enter_fiber_diagnostics(&mut self, id: ObjectId) -> (i32, Option<(i32, i32)>) {
        let current = self.settings.error_reporting;
        let silence = self.silence_base.take();
        let inherited = silence.filter(|(_, masked)| *masked == current)
            .map_or(current, |(base, _)| base);
        self.settings.error_reporting = self.fiber_error_reporting.remove(&id).unwrap_or(inherited);
        (current, silence)
    }

    fn leave_fiber_diagnostics(&mut self, id: ObjectId, caller: (i32, Option<(i32, i32)>), suspended: bool) {
        if suspended {
            self.fiber_error_reporting.insert(id, self.settings.error_reporting);
        }
        self.settings.error_reporting = caller.0;
        self.silence_base = caller.1;
    }

    fn advance_fiber(&mut self, previous: State, method: &str, args: Rc<[V]>) -> R<(State, V)> {
        match previous {
            State::Unstarted(callback) => {
                let closure = self.closure_from_callable(&Frame::default(), &[callback.share()])?;
                let function = if let V::Object(id) = closure {
                    self.closures.get(&id).cloned()
                } else {
                    None
                };
                let Some(function) = function else {
                    let result = self.invoke(&callback, args.iter().map(V::share).collect())?;
                    return Ok((State::Returned(result), V::Null));
                };
                let receiver = function.captures.get("$this").and_then(fiber_calls::receiver);
                if function.body.is_generator() {
                    let result =
                        self.call(function, "", receiver, args.iter().map(V::share).collect())?;
                    return Ok((State::Returned(result), V::Null));
                }
                let site = self.call_trace.site.take();
                let result = (|| {
                    let trace_args = self.trace_arguments(&function, &args)?;
                    self.call_trace
                        .enter(&function.ctx, receiver, trace_args.clone())?;
                    let result = (|| {
                        let frame =
                            self.prepare_call_frame(&function, "", receiver, args, &[], false)?;
                        let mut continuation = generators::Generator::fiber(
                            frame,
                            function.body.code.clone(),
                            trace_args,
                        );
                        self.resume(&mut continuation, None)?;
                        Ok(Self::fiber_result(continuation))
                    })();
                    self.call_trace.leave();
                    result
                })();
                self.call_trace.site = site;
                result
            }
            State::Suspended(mut continuation) => {
                let site = self.call_trace.site.take();
                let trace_args = continuation
                    .fiber_trace_args
                    .as_ref()
                    .ok_or("missing fiber trace")?
                    .clone();
                let receiver = continuation.frame.vars.get("$this").and_then(fiber_calls::receiver);
                self.call_trace
                    .enter(&continuation.frame.ctx, receiver, trace_args)?;
                let result = (|| {
                    let next = args.first().map(V::share);
                    if method == "throw" {
                        let exception = next.ok_or("Fiber::throw requires a throwable")?;
                        if !self.is_a(&self.object_class(&exception)?, "Throwable") {
                            return self.native_exception("TypeError", "Fiber::throw(): Argument #1 ($exception) must be of type Throwable".into());
                        }
                        self.gen_catch(&mut continuation, exception)?;
                        self.resume(&mut continuation, None)?;
                    } else {
                        self.resume(&mut continuation, next)?;
                    }
                    Ok(Self::fiber_result(continuation))
                })();
                self.call_trace.leave();
                self.call_trace.site = site;
                result
            }
            _ => Err("fiber cannot advance".into()),
        }
    }

    fn fiber_result(mut continuation: generators::Generator) -> (State, V) {
        if let Some(value) = continuation.result.take() {
            (State::Returned(value), V::Null)
        } else {
            let value = continuation.item.take().map_or(V::Null, |pair| pair.1);
            (State::Suspended(continuation), value)
        }
    }

    pub(super) fn force_close_fiber(&mut self, id: ObjectId) -> R<()> {
        let Some(State::Suspended(mut continuation)) = self.fibers.insert(id, State::Running)
        else {
            return Err("fiber must be suspended to close".into());
        };
        let caller = self.call_trace.site.take();
        let activation = self.enter_fiber_diagnostics(id);
        self.active_fibers.push(V::Object(id));
        self.closing_fiber += 1;
        let receiver = continuation.frame.vars.get("$this").and_then(fiber_calls::receiver);
        let args = continuation.fiber_trace_args.clone().unwrap_or_default();
        let result = self.call_trace.enter(&continuation.frame.ctx, receiver, args).and_then(|()| {
            let result = self.gen_return(&mut continuation, V::Null);
            self.call_trace.leave();
            result
        });
        self.closing_fiber -= 1;
        self.leave_fiber_diagnostics(id, activation, false);
        self.active_fibers.pop();
        self.call_trace.site = caller;
        self.fibers.insert(id, State::Failed);
        result
    }

    pub(super) fn fiber_suspend_statement(
        &mut self,
        frame: &mut Frame,
        stmt: &Tokens,
    ) -> R<Option<(V, Delivery)>> {
        let (expr, output) = delivery(stmt);
        if let Some(value) = self.suspension_value(frame, expr)? {
            return Ok(Some((value, output)));
        }
        if let Some(rank) = mano_amiga::operator(expr) {
            let op = match s(expr, rank) {
                "+" => "+",
                "-" => "-",
                "*" => "*",
                "/" => "/",
                "%" => "%",
                "." => ".",
                _ => return Ok(None),
            };
            let rhs = &expr[rank + 1..];
            if Self::suspension_tokens(&frame.ctx, rhs).is_some() {
                let left = self.eval(frame, &expr[..rank])?;
                let value = self
                    .suspension_value(frame, rhs)?
                    .ok_or("fiber suspend operand")?;
                return Ok(Some((
                    value,
                    Delivery::Operation(op, left, Box::new(output)),
                )));
            }
        }
        Ok(None)
    }

    fn suspension_tokens<'a>(context: &Context, mut expr: &'a Tokens) -> Option<&'a Tokens> {
        while matches!(expr, [group] if group.s() == "(") {
            expr = expr[0].body();
        }
        let split = expr.len().checked_sub(3)?;
        let (class, tail) = expr.split_at(split);
        let [scope, call, args] = tail else {
            return None;
        };
        let class = spelling(class);
        if scope.s() == "::"
            && call.s().eq_ignore_ascii_case("suspend")
            && args.s() == "("
            && context.resolve(&class).eq_ignore_ascii_case("Fiber")
        {
            Some(args.body())
        } else {
            None
        }
    }

    fn suspension_value(&mut self, frame: &mut Frame, expr: &Tokens) -> R<Option<V>> {
        let Some(args) = Self::suspension_tokens(&frame.ctx, expr) else {
            return Ok(None);
        };
        if args.is_empty() {
            return Ok(Some(V::Null));
        }
        if seek(args, ",").is_ok() {
            return self.native_exception(
                "ArgumentCountError",
                "Fiber::suspend() expects at most 1 argument".into(),
            );
        }
        self.eval(frame, args).map(Some)
    }
}
