//! Calls suspended during argument evaluation retain their ordinary binder state.
use super::*;
use crate::execution::units::call_arguments::{Arguments, Binding, Destination};

pub(super) enum Callable {
    Named(String, Option<u32>),
    Value(V),
    Method(V, String),
    Construct(String),
}

pub(super) enum PendingArgument {
    Slot(Destination),
    Unpack,
}

pub(super) struct Call {
    target: Callable,
    function: Option<Rc<Function>>,
    binding: Binding,
    tail: std::vec::IntoIter<Code>,
}

pub(super) enum CallProgress {
    Complete(Callable, Arguments),
    Suspended(Box<Call>, PendingArgument, Code),
}

impl Call {
    pub(super) fn new(request: &Request, frame: &Frame, target: Callable, tokens: &Tokens) -> R<Self> {
        let function = match &target {
            Callable::Named(name, _) => request.function_at(&frame.ctx, name),
            Callable::Value(value) => request.callback_function(value)?,
            Callable::Method(receiver, name) => request.method(&request.object_class(receiver)?, name),
            Callable::Construct(class) => request.method(class, "__construct"),
        };
        if function.as_ref().is_some_and(|function| function.params.has_ampersand()) {
            return Err("suspended reference argument".into());
        }
        let binding = Binding::suspended(function.is_none());
        let tail = parts(tokens).map(Code::from).collect::<Vec<_>>().into_iter();
        Ok(Self { target, function, binding, tail })
    }

    pub(super) fn roots<'a>(&'a self, roots: &mut Vec<&'a V>) {
        if let Callable::Value(value) | Callable::Method(value, _) = &self.target {
            roots.push(value);
        }
        self.binding.roots(roots);
    }
}

impl Request {
    pub(super) fn suspended_callable(&mut self, frame: &mut Frame, head: &Tokens) -> R<Callable> {
        match head {
            [word] if !word.s().starts_with('$') && word.body().is_empty() => {
                Ok(Callable::Named(word.s().into(), word.source_line()))
            }
            [keyword, class] if keyword.s() == "new" => {
                let class = frame.ctx.resolve(class.s());
                self.ensure(&class)?;
                Ok(Callable::Construct(class))
            }
            [place, member, name] if member.s() == "->" && !name.s().starts_with('$') => {
                let receiver = self.eval(frame, std::slice::from_ref(place))?;
                Ok(Callable::Method(receiver, name.s().into()))
            }
            [value] if value.s().starts_with('$') || value.s() == "(" => {
                self.eval(frame, std::slice::from_ref(value)).map(Callable::Value)
            }
            _ => Err("unsupported suspended callable".into()),
        }
    }

    pub(super) fn continue_suspended_call(&mut self, frame: &mut Frame, mut call: Call) -> R<CallProgress> {
        while let Some(tokens) = call.tail.next() {
            let (argument, expression) = if s(&tokens, 0) == "..." {
                (PendingArgument::Unpack, &tokens[1..])
            } else {
                let (key, expression) = if s(&tokens, 1) == ":" {
                    (text(s(&tokens, 0))?, &tokens[2..])
                } else {
                    (V::Int(0), &tokens[..])
                };
                let (slot, _) = self.next_argument(&mut call.binding, call.function.as_deref(), &key, false)?;
                (PendingArgument::Slot(slot), expression)
            };
            if contains_yield(expression) {
                return Ok(CallProgress::Suspended(Box::new(call), argument, Code::from(expression)));
            }
            let value = self.eval(frame, expression)?;
            self.store_suspended_argument(&mut call, argument, value)?;
        }
        Ok(CallProgress::Complete(call.target, call.binding.into_arguments()))
    }

    pub(super) fn store_suspended_argument(&mut self, call: &mut Call, argument: PendingArgument, value: V) -> R<()> {
        match argument {
            PendingArgument::Slot(slot) => call.binding.store(slot, value),
            PendingArgument::Unpack => {
                for (key, value) in self.unpack_values(value, "argument")? {
                    let (slot, _) = self.next_argument(&mut call.binding, call.function.as_deref(), &key, true)?;
                    call.binding.store(slot, self.dynamic_return(value)?);
                }
            }
        }
        Ok(())
    }

    pub(super) fn invoke_suspended_call(
        &mut self, frame: &Frame, target: Callable, arguments: Arguments,
    ) -> R<V> {
        match target {
            Callable::Named(name, line) => {
                if let Some(function) = self.function_at(&frame.ctx, &name) {
                    self.call_bound(function, "", None, arguments, false)
                } else if arguments.named.is_empty() {
                    self.named_at(frame, &name, arguments.values, line, false)
                } else if native_arguments::has_signature(&name) {
                    self.invoke_named_native(frame, &name, arguments, line)
                } else {
                    self.raise_error(format!("Unknown named parameter ${}", arguments.named[0].0))
                }
            }
            Callable::Value(callback) => self.invoke_bound(&callback, arguments, false),
            Callable::Method(receiver, name) => self.dispatch_bound(frame, &receiver, &name, arguments, false, None, None, None, false),
            Callable::Construct(class) => self.new_object_bound(&class, arguments),
        }
    }
}
