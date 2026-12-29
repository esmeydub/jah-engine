//! Update a data value with PHP's increment/decrement contracts.
use super::super::string_increment;
use super::*;

impl Request {
    pub(super) fn update_number(&mut self, frame: &Frame, value: &V, increment: bool) -> R<V> {
        let operation = if increment { "increment" } else { "decrement" };
        match value {
            V::Bool(_) | V::Null if !(increment && matches!(value, V::Null)) => {
                let name = if increment { "Increment" } else { "Decrement" };
                let kind = if matches!(value, V::Bool(_)) {
                    "bool"
                } else {
                    "null"
                };
                self.unit_warning(
                    frame,
                    None,
                    &format!("{name} on type {kind} has no effect, this will change in the next major version of PHP"),
                )?;
                Ok(value.share())
            }
            V::Array(_) | V::Object(_) => {
                let kind = self.value_type(value)?;
                self.native_exception("TypeError", format!("Cannot {operation} {kind}"))
            }
            V::Bytes(bytes) => {
                string_increment::charge(&mut self.work, bytes.len())
                    .map_err(|error| format!("string {operation} {error:?}"))?;
                match string_increment::update(bytes, increment, OUTPUT_LIMIT) {
                    Err(super::super::Error::UnsupportedOperands) => {
                        string_increment::charge(&mut self.work, bytes.len())
                            .map_err(|error| format!("string {operation} {error:?}"))?;
                        let message =
                            std::str::from_utf8(string_increment::message(bytes, increment))
                                .map_err(|_| "increment diagnostic")?;
                        self.unit_deprecation(frame, message)?;
                        string_increment::after_diagnostic(bytes, increment, OUTPUT_LIMIT)
                            .map_err(|error| format!("string {operation} {error:?}"))
                    }
                    result => result.map_err(|error| format!("string {operation} {error:?}")),
                }
            }
            _ => super::super::binary(
                if increment {
                    Op::IncrementNumeric
                } else {
                    Op::DecrementNumeric
                },
                value,
                &V::Int(1),
                OUTPUT_LIMIT,
            )
            .map_err(|error| format!("{operation} {error:?}")),
        }
    }
}
