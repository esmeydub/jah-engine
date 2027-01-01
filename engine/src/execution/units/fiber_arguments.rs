//! Evaluate arguments once across suspension, retaining prior values and
//! destinations in the outer call until the inner call returns.
use super::*;
use call_arguments::{Binding, Destination};
use fibers::Delivery;

pub(super) enum Argument {
    Slot(Destination),
    Unpack,
}

pub(super) enum Progress {
    Returned(V, Delivery),
    Suspended(V, Delivery),
    User(Box<fiber_calls::Pending>),
    Generator(Box<generators::fiber_bridge::Pending>),
}

pub(super) struct Invocation {
    name: String,
    line: Option<u32>,
    function: Option<Rc<Function>>,
    binding: Binding,
    tail: std::vec::IntoIter<Code>,
    finish: Delivery,
    depth: usize,
}

impl Invocation {
    pub(super) fn roots<'a>(&'a self, roots: &mut Vec<&'a V>) {
        self.binding.roots(roots);
        self.finish.roots(roots);
    }
}

impl Delivery {
    fn chain(self, after: Delivery) -> Delivery {
        match self {
            Self::Discard => after,
            Self::Invoke(name, line, next) => Self::Invoke(name, line, Box::new(next.chain(after))),
            Self::Operation(operator, left, next) => Self::Operation(operator, left, Box::new(next.chain(after))),
            Self::Arguments(mut call, slot) => {
                call.finish = call.finish.chain(after);
                Self::Arguments(call, slot)
            }
            terminal => terminal,
        }
    }
}

impl Progress {
    fn chain(self, after: Delivery) -> Self {
        match self {
            Self::Returned(value, next) => Self::Returned(value, next.chain(after)),
            Self::Suspended(value, next) => Self::Suspended(value, next.chain(after)),
            Self::User(mut call) => {
                call.target = call.target.chain(after);
                Self::User(call)
            }
            Self::Generator(mut call) => {
                call.delivery = call.delivery.chain(after);
                Self::Generator(call)
            }
        }
    }
}

impl Request {
    pub(super) fn fiber_argument_call(&mut self, frame: &mut Frame, statement: &Tokens) -> R<Option<Progress>> {
        let (expression, finish) = fibers::delivery(statement);
        self.plan_fiber_arguments(frame, expression, finish, 0)
    }

    fn plan_fiber_arguments(
        &mut self, frame: &mut Frame, expression: &Tokens, finish: Delivery, depth: usize,
    ) -> R<Option<Progress>> {
        let Some((group, head)) = expression.split_last() else { return Ok(None) };
        if group.s() != "(" || head.is_empty()
            || !head.iter().all(|token| control::label(token.s()) || token.s() == "\\")
            || !parts(group.body()).any(|operand| self.reaches_suspend(&frame.ctx, operand, &mut HashSet::new()))
        {
            return Ok(None);
        }
        if depth >= 16 {
            return Err("fiber argument nesting limit".into());
        }
        let name = spelling(head);
        let function = self.function_at(&frame.ctx, &name);
        if function.is_none() && !self.has_function(&name.trim_start_matches('\\').to_ascii_lowercase()) {
            return Ok(None);
        }
        let tail = parts(group.body()).map(Code::from).collect::<Vec<_>>().into_iter();
        let keep_names = function.is_none() && native_arguments::has_signature(name.trim_start_matches('\\'));
        let binding = Binding::suspended(keep_names);
        let line = head.last().and_then(T::source_line);
        self.evaluate_fiber_arguments(frame, Invocation { name, line, function, binding, tail, finish, depth }).map(Some)
    }

    pub(super) fn resume_fiber_arguments(
        &mut self, frame: &mut Frame, mut invocation: Invocation, slot: Argument, value: V,
    ) -> R<Progress> {
        self.store_fiber_argument(&mut invocation, slot, value)?;
        self.evaluate_fiber_arguments(frame, invocation)
    }

    fn evaluate_fiber_arguments(&mut self, frame: &mut Frame, mut call: Invocation) -> R<Progress> {
        while let Some(tokens) = call.tail.next() {
            let (slot, operand, by_ref) = if s(&tokens, 0) == "..." {
                (Argument::Unpack, &tokens[1..], false)
            } else {
                let (key, operand) = if s(&tokens, 1) == ":" {
                    (text(s(&tokens, 0))?, &tokens[2..])
                } else {
                    (V::Int(0), &tokens[..])
                };
                let (slot, by_ref) = self.next_argument(&mut call.binding, call.function.as_deref(), &key, false)?;
                (Argument::Slot(slot), operand, by_ref)
            };
            if by_ref {
                let Argument::Slot(slot) = slot else { return Err("fiber reference argument".into()) };
                let value = match self.bind_argument(frame, operand) {
                    Err(error) if error == "reference argument must be addressable" => {
                        self.eval(frame, operand)?;
                        let function = call.function.as_deref().ok_or("fiber reference parameter")?;
                        return self.reference_argument_error(function, &slot, &call.binding);
                    }
                    result => result?,
                };
                call.binding.store(slot, value);
                continue;
            }
            if let Some(progress) = self.suspend_fiber_operand(frame, operand, call.depth + 1)? {
                return Ok(progress.chain(Delivery::Arguments(Box::new(call), slot)));
            }
            let value = self.eval(frame, operand)?;
            self.store_fiber_argument(&mut call, slot, value)?;
        }
        let arguments = call.binding.into_arguments();
        let value = if let Some(function) = call.function {
            if !function.body.is_generator()
                && self.reaches_suspend(&function.ctx, &function.body.code, &mut HashSet::new())
            {
                return self.prepared_named_fiber_call(function, arguments, call.finish)
                    .map(Box::new).map(Progress::User);
            }
            self.call_bound(function, "", None, arguments, false)?
        } else if arguments.named.is_empty() {
            self.named_at(frame, &call.name, arguments.values, call.line, false)?
        } else {
            let name = call.name.trim_start_matches('\\');
            self.invoke_named_native(frame, name, arguments, call.line)?
        };
        Ok(Progress::Returned(value, call.finish))
    }

    fn store_fiber_argument(&mut self, call: &mut Invocation, slot: Argument, value: V) -> R<()> {
        match slot {
            Argument::Slot(target) => {
                let value = self.dynamic_return(value)?;
                call.binding.store(target, value);
            }
            Argument::Unpack => {
                for (key, value) in self.unpack_values(value, "argument")? {
                    let (target, by_ref) = self.next_argument(&mut call.binding, call.function.as_deref(), &key, true)?;
                    let value = if by_ref { value } else { self.dynamic_return(value)? };
                    call.binding.store(target, value);
                }
            }
        }
        Ok(())
    }

    fn suspend_fiber_operand(&mut self, frame: &mut Frame, mut operand: &Tokens, depth: usize) -> R<Option<Progress>> {
        while let [group] = operand {
            if group.s() != "(" {
                break;
            }
            operand = group.body();
        }
        if let Some((value, delivery)) = self.fiber_suspend_statement(frame, operand)? {
            return Ok(Some(Progress::Suspended(value, delivery)));
        }
        if let Some(next) = self.plan_fiber_arguments(frame, operand, Delivery::Discard, depth)? {
            return Ok(Some(next));
        }
        if let Some(next) = self.prepare_generator_call(frame, operand)? {
            return Ok(Some(Progress::Generator(Box::new(next))));
        }
        if let Some(next) = self.nested_fiber_call(frame, operand)? {
            return Ok(Some(Progress::User(Box::new(next))));
        }
        Ok(None)
    }
}
