//! Introspection reads live named parameter slots and the original extras.
//! Named variadic values are outside the positional func_get_args() result.
use super::*;

impl Request {
    pub(super) fn frame_arguments(&mut self, frame: &Frame, name: &str, args: Vec<V>) -> R<V> {
        let single = name == "func_get_arg";
        if single && args.len() != 1 || !single && !args.is_empty() {
            let expected = if single {
                "exactly 1 argument"
            } else {
                "exactly 0 arguments"
            };
            let error = format!("{name}() expects {expected}, {} given", args.len());
            return self.argument_introspection_error(name, args, "ArgumentCountError", error);
        }
        let position = if single {
            let contract = call_types::Contract {
                groups: vec![vec!["int".into()]],
            };
            let value = self.dynamic_return(args[0].share())?;
            let accepted = self.coerce_call_value(
                &frame.ctx,
                &contract,
                &value,
                self.call_trace.site_strict(),
            )?;
            let Some(V::Int(index)) = accepted else {
                let actual = self.call_diagnostic_type(&value)?;
                let error = format!(
                    "func_get_arg(): Argument #1 ($position) must be of type int, {actual} given"
                );
                return self.argument_introspection_error(name, args, "TypeError", error);
            };
            if index < 0 {
                return self.argument_introspection_error(
                    name,
                    args,
                    "ValueError",
                    "func_get_arg(): Argument #1 ($position) must be greater than or equal to 0"
                        .into(),
                );
            }
            Some(index)
        } else {
            None
        };
        if frame.ctx.function.is_empty() {
            let error = if name == "func_num_args" {
                "func_num_args() must be called from a function context".into()
            } else {
                format!("{name}() cannot be called from the global scope")
            };
            return self.argument_introspection_error(name, args, "Error", error);
        }
        if let Some(index) = position {
            let index = usize::try_from(index).unwrap_or(usize::MAX);
            if index >= frame.args.len() {
                return self.argument_introspection_error(name, args, "ValueError",
                    "func_get_arg(): Argument #1 ($position) must be less than the number of the arguments passed to the currently executed function".into());
            }
            return self.frame_positional_argument(frame, index);
        }
        if name == "func_num_args" {
            return Ok(V::Int(frame.args.len() as i64));
        }
        let values = (0..frame.args.len())
            .map(|index| self.frame_positional_argument(frame, index))
            .collect::<R<Vec<_>>>()?;
        self.list(&values)
    }

    fn frame_positional_argument(&self, frame: &Frame, index: usize) -> R<V> {
        let name = frame.parameters.as_ref().and_then(|params| {
            let slot = params.slots().get(index)?;
            (!slot.variadic).then_some(params[slot.name?].s())
        });
        let value = match name {
            Some(name) => frame.vars.snapshot(name),
            None => frame.args[index].share(),
        };
        let value = self
            .heap
            .dereference(&value)
            .map_err(|_| "argument introspection reference")?;
        Ok(if matches!(value, V::Undefined) {
            V::Null
        } else {
            value.share()
        })
    }

    fn argument_introspection_error<T>(
        &mut self,
        name: &str,
        args: Vec<V>,
        class: &str,
        message: String,
    ) -> R<T> {
        let mut scope = Context::default();
        scope.function = name.into();
        self.call_trace.enter(&scope, None, args.into())?;
        let result = self.native_exception(class, message);
        self.call_trace.leave();
        result
    }
}
