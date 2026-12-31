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
        self.scoped_class_constant(frame, class, name)
    }

    pub(super) fn scoped_class_constant(&mut self, frame: &Frame, class: &str, name: &str) -> R<V> {
        let scope = &frame.ctx.class;
        let mut current = class;
        let owner = loop {
            let Some(owner) = self.lookup_declared_type(current) else {
                let display = name.split('\0').next().unwrap_or_default();
                return self.raise_error(format!("Undefined constant {class}::{display}"));
            };
            let visibility = owner.constant_access.get(name).copied().unwrap_or("public");
            if owner.constants.contains_key(name) && (owner.declared.eq_ignore_ascii_case(class) || visibility != "private") {
                break owner;
            }
            current = &owner.base;
        };
        if owner.kind == "trait" {
            let trait_name = &owner.declared;
            return self.raise_error(format!("Cannot access trait constant {trait_name}::{name} directly"));
        }
        let visibility = owner.constant_access.get(name).copied().unwrap_or("public");
        let allowed = match visibility {
            "private" => scope.eq_ignore_ascii_case(&owner.declared),
            "protected" => !scope.is_empty() && (self.is_a(scope, &owner.declared) || self.is_a(&owner.declared, scope)),
            _ => true,
        };
        if !allowed {
            return self.raise_error(format!("Cannot access {visibility} constant {class}::{name}"));
        }
        let owner = owner.declared.clone();
        self.deprecated_constant(&owner, name)?;
        self.class_constant_value(&owner, name)
    }
}
