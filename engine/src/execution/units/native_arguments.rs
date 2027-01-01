//! Native PHP signatures used when calls supply arguments by name.
use super::call_arguments::Arguments;
use super::*;

enum DefaultValue {
    Required,
    Explicit,
    Null,
    Bool(bool),
    Int(i64),
    Text(&'static str),
}
use DefaultValue::{Bool, Explicit, Int, Null, Required, Text};

enum Signature {
    Fixed(&'static [(&'static str, DefaultValue)]),
    PositionalOnly,
    VariadicArraySort,
    Callback,
    Assertion,
}

fn signature(name: &str) -> Option<Signature> {
    Some(match name {
        "array_slice" => Signature::Fixed(&[("array", Required), ("offset", Required), ("length", Null), ("preserve_keys", Bool(false))]),
        "array_unique" => Signature::Fixed(&[("array", Required), ("flags", Int(2))]),
        "array_keys" => Signature::Fixed(&[("array", Required), ("filter_value", Explicit), ("strict", Bool(false))]),
        "str_pad" => Signature::Fixed(&[("string", Required), ("length", Required), ("pad_string", Text(" ")), ("pad_type", Int(1))]),
        "highlight_string" => Signature::Fixed(&[("string", Required), ("return", Bool(false))]),
        "ord" => Signature::Fixed(&[("character", Required)]),
        "array_filter" => Signature::Fixed(&[("array", Required), ("callback", Null), ("mode", Int(0))]),
        "strlen" => Signature::Fixed(&[("string", Required)]),
        "array_multisort" => Signature::VariadicArraySort,
        "str_replace" | "str_ireplace" => Signature::Fixed(&[("search", Required), ("replace", Required), ("subject", Required), ("count", Null)]),
        "array_merge" | "array_diff_key" | "array_intersect_key" | "array_replace" => Signature::PositionalOnly,
        "call_user_func" => Signature::Callback,
        "assert" => Signature::Assertion,
        "exit" | "die" => Signature::Fixed(&[("status", Int(0))]),
        _ => return None,
    })
}

pub(super) fn has_signature(name: &str) -> bool {
    signature(&name.to_ascii_lowercase()).is_some()
}

impl Request {
    pub(super) fn native_named_callback(&self, callable: &V) -> bool {
        matches!(callable, V::Bytes(_))
            && string(callable).is_ok_and(|name| {
                self.function_at(&Context::default(), &name).is_none() && has_signature(&name)
            })
    }

    pub(super) fn bind_assert_arguments(&mut self, args: Arguments) -> R<Vec<V>> {
        self.bind_fixed_native_arguments("assert", args, &[("assertion", Required), ("description", Null)])
    }

    fn bind_fixed_native_arguments(
        &mut self, name: &str, mut args: Arguments,
        parameters: &[(&str, DefaultValue)],
    ) -> R<Vec<V>> {
        for (key, value) in args.named {
            let Some(index) = parameters.iter().position(|(parameter, _)| *parameter == key) else {
                return self.raise_error(format!("Unknown named parameter ${key}"));
            };
            if args.values.len() <= index {
                args.values.resize_with(index + 1, || V::Undefined);
            }
            if !matches!(args.values[index], V::Undefined) {
                return self.raise_error(format!("Named parameter ${key} overwrites previous argument"));
            }
            args.values[index] = value;
        }
        for (index, value) in args.values.iter_mut().enumerate() {
            if !matches!(value, V::Undefined) {
                continue;
            }
            let (parameter, default) = &parameters[index];
            *value = match default {
                Required | Explicit => {
                    let detail = if matches!(default, Required) {
                        "not passed"
                    } else {
                        "must be passed explicitly, because the default value is not known"
                    };
                    return self.native_exception("ArgumentCountError", format!(
                        "{name}(): Argument #{} (${parameter}) {detail}", index + 1,
                    ));
                }
                Null => V::Null,
                Bool(value) => V::Bool(*value),
                Int(value) => V::Int(*value),
                Text(value) => text(value)?,
            };
        }
        Ok(args.values)
    }

    pub(super) fn invoke_forwarded_native(
        &mut self, caller: &Frame, name: &str, args: Arguments, line: Option<u32>,
    ) -> R<V> {
        let lower = name.trim_start_matches('\\').to_ascii_lowercase();
        if matches!(lower.as_str(), "str_replace" | "str_ireplace") {
            let destination = args.values.get(3).or_else(|| {
                args.named.iter().find_map(|(key, value)| (key == "count").then_some(value))
            });
            if destination.is_some_and(|value| !matches!(value, V::Reference(_))) {
                self.unit_warning(caller, line, &format!(
                    "{lower}(): Argument #4 ($count) must be passed by reference, value given"
                ))?;
            }
        }
        self.invoke_named_native(caller, &lower, args, line)
    }

    pub(super) fn invoke_named_native(
        &mut self,
        caller: &Frame,
        name: &str,
        mut args: Arguments,
        line: Option<u32>,
    ) -> R<V> {
        let name = name.to_ascii_lowercase();
        if args.named.is_empty() {
            return self.named_at(caller, &name, args.values, line, false);
        }
        match signature(&name) {
            Some(Signature::Callback) => {
                let callable = if args.values.is_empty() {
                    let Some(index) = args.named.iter().position(|(name, _)| name == "callback") else {
                        return self.native_exception("ArgumentCountError", format!("{name}(): Argument #1 ($callback) not passed"));
                    };
                    args.named.remove(index).1
                } else {
                    if args.named.iter().any(|(name, _)| name == "callback") {
                        return self.raise_error("Named parameter $callback overwrites previous argument".into());
                    }
                    args.values.remove(0)
                };
                let args = self.bind_forwarded_values(&callable, args)?;
                self.callback_invoke(caller, &callable, args, line, &name)
            }
            Some(Signature::Assertion) => self.assert_named(caller, args, None),
            Some(Signature::Fixed(parameters)) => {
                let values = self.bind_fixed_native_arguments(&name, args, parameters)?;
                self.named_at(caller, &name, values, line, false)
            }
            Some(Signature::VariadicArraySort) => self.invoke_named_multisort(caller, args),
            Some(Signature::PositionalOnly) => self.native_exception(
                "ArgumentCountError",
                format!("{name}() does not accept unknown named parameters"),
            ),
            None => Err("missing native named signature".into()),
        }
    }
}
