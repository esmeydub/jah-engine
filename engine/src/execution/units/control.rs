//! Non-local control flow stays inside one request.
use super::{s, string, Flow, Frame, Request, Tokens, OUTPUT_LIMIT, R, V};
pub(super) fn label(word: &str) -> bool {
    let mut it = word.bytes();
    it.next()
        .is_some_and(|b| b == b'_' || b.is_ascii_alphabetic() || b >= 128)
        && it.all(|b| b == b'_' || b.is_ascii_alphanumeric() || b >= 128)
}
pub(super) fn exit_name(name: &str) -> bool {
    name.eq_ignore_ascii_case("exit") || name.eq_ignore_ascii_case("die")
}

pub(super) fn exit_callable(body: &Tokens) -> bool {
    matches!(body, [group] if group.s() == "(" && matches!(group.body(), [marker] if marker.s() == "..."))
}

mod jumps;
mod protected;

impl Request {
    pub(super) fn emit_value(&mut self, f: &Frame, mut val: V) -> R<()> {
        if matches!(val, V::Object(_) | V::Array(_)) || self.settings.precision() != 14 && matches!(val, V::Float(_)) {
            val = self.cast_value(f,"string",val)?;
        }
        let text;
        let bytes = if let V::Bytes(ref b) = val {
            b.as_bytes()
        } else {
            text = string(&val)?;
            text.as_bytes()
        };
        crate::memory::reserve(&mut self.output, bytes.len(), OUTPUT_LIMIT)
            .map_err(|_| "output limit")?;
        self.output.extend_from_slice(bytes);
        Ok(())
    }
    pub(super) fn terminate(&mut self, f: &mut Frame, body: &Tokens) -> R<Flow> {
        let arg = if body.len() == 1 && s(body, 0) == "(" {
            body[0].body()
        } else {
            body
        };
        let status = if arg.is_empty() {
            0
        } else {
            let val = self.eval(f, arg)?;
            match val {
                V::Int(n) => i32::from(n as u8),
                other => {
                    self.emit_value(f, other)?;
                    0
                }
            }
        };
        self.set_exit_status(status)
    }

    pub(super) fn terminate_native(&mut self, frame: &Frame, args: Vec<V>) -> R<V> {
        if args.len() > 1 {
            return self.native_exception("ArgumentCountError", format!("exit() expects at most 1 argument, {} given", args.len()));
        }
        let Some(value) = args.first() else { return self.set_exit_status(0) };
        let value = self.heap.dereference(value).map_err(|_| "exit status reference")?.share();
        let strict = self.call_trace.scope_strict(&frame.ctx);
        let status = match value {
            V::Int(number) => i32::from(number as u8),
            V::Bytes(_) => {
                self.emit_value(frame, value)?;
                0
            }
            V::Bool(value) if !strict => i32::from(value),
            V::Null if !strict => {
                self.unit_deprecation_at(frame, Some(self.call_trace.current_line()),
                    "exit(): Passing null to parameter #1 ($status) of type string|int is deprecated")?;
                0
            }
            V::Float(number) if !strict && number >= i64::MIN as f64 && number < -(i64::MIN as f64) => {
                if number.fract() != 0.0 {
                    let label = string(&value)?;
                    self.unit_deprecation_at(frame, Some(self.call_trace.current_line()),
                        &format!("Implicit conversion from float {label} to int loses precision"))?;
                }
                i32::from(number as i64 as u8)
            }
            V::Float(_) if !strict => {
                let message = self.cast_value(frame, "string", value)?;
                self.emit_value(frame, message)?;
                0
            }
            V::Object(_) if !strict && self.is_a(&self.object_class(&value)?, "Stringable") => {
                self.emit_value(frame, value)?;
                0
            }
            _ => {
                let actual = self.call_diagnostic_type(&value)?;
                return self.native_exception("TypeError", format!(
                    "exit(): Argument #1 ($status) must be of type string|int, {actual} given"
                ));
            }
        };
        self.set_exit_status(status)
    }

    fn set_exit_status<T>(&mut self, status: i32) -> R<T> {
        self.exit_status = Some(status);
        self.thrown = None;
        Err("request terminated".into())
    }
}

#[cfg(test)]
mod tests;
