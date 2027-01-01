//! Resolve PHP class constants whose names are computed at runtime.
use super::*;

impl Request {
    pub(super) fn resolve_global_constant(&mut self, frame: &Frame, spelling: &str) -> R<V> {
        if !spelling.contains('\\') {
            if spelling.eq_ignore_ascii_case("true") { return Ok(V::Bool(true)); }
            if spelling.eq_ignore_ascii_case("false") { return Ok(V::Bool(false)); }
            if spelling.eq_ignore_ascii_case("null") { return Ok(V::Null); }
        }
        let name = qualify(&frame.ctx.ns, spelling);
        if let Some(value) = self.declared.get(&name) {
            return Ok(value.share());
        }
        if let Some(value) = self.global_constant_with_diagnostic(frame, &name, None)? {
            return Ok(value);
        }
        if !frame.ctx.ns.is_empty() && !spelling.contains('\\') {
            if let Some(value) = self.declared.get(spelling) {
                return Ok(value.share());
            }
            if let Some(value) = self.global_constant_with_diagnostic(frame, spelling, None)? {
                return Ok(value);
            }
        }
        self.raise_error(format!("Undefined constant \"{name}\""))
    }

    pub(super) fn global_constant_with_diagnostic(
        &mut self, frame: &Frame, name: &str, line: Option<u32>,
    ) -> R<Option<V>> {
        let value = self.constants.lookup(name.as_bytes(), DEFAULT_LIMITS).map_err(|_| "constant lookup")?;
        if name == "E_STRICT" && value.is_some() {
            self.unit_deprecation_at(frame, line, "Constant E_STRICT is deprecated")?;
        }
        Ok(value)
    }

    pub(super) fn construction_target(&mut self, frame: &mut Frame, tokens: &Tokens) -> R<V> {
        if let [token] = tokens {
            let keyword = token.s();
            if ["self", "parent", "static"].iter().any(|name| keyword.eq_ignore_ascii_case(name)) {
                if frame.ctx.class.is_empty() {
                    return self.raise_error(format!("Cannot access \"{keyword}\" when no class scope is active"));
                }
                if keyword.eq_ignore_ascii_case("parent")
                    && self.classes.get(&frame.ctx.class.to_ascii_lowercase()).is_none_or(|class| class.base.is_empty())
                {
                    return self.raise_error("Cannot access \"parent\" when current class scope has no parent".into());
                }
            }
        }
        self.target(frame, tokens)
    }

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
