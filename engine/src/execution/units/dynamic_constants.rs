//! Resolve PHP class constants whose names are computed at runtime.
use super::*;

impl Request {
    pub(super) fn dynamic_class_constant(&mut self, frame: &Frame, class: &str, name: V) -> R<V> {
        let V::Bytes(name) = name else {
            let kind = self.value_type(&name)?;
            return self.raise_error(format!("Cannot use value of type {kind} as class constant name"));
        };
        let name = std::str::from_utf8(name.as_bytes()).map_err(|_| "constant name encoding")?;
        if name.eq_ignore_ascii_case("class") {
            return text(class);
        }
        if class.eq_ignore_ascii_case(&frame.ctx.class) {
            if let Some(value) = frame.declared_constants.get(name) {
                return Ok(value.share());
            }
        }
        let owner = match self.static_owner(frame, class, name, true) {
            Ok(owner) => owner,
            Err(error) if error.starts_with("unknown static ") => {
                let display = name.split('\0').next().unwrap_or_default();
                return self.raise_error(format!("Undefined constant {class}::{display}"));
            }
            Err(error) => return Err(error),
        };
        self.deprecated_constant(&owner, name)?;
        self.class_constant_value(&owner, name)
    }
}
