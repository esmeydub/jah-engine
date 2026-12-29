//! Built-in scalar and resolved class contracts for unit property writes.
use super::*;

impl Request {
    pub(super) fn convert_field(&mut self, id: ObjectId, field: &str, value: V) -> R<Option<V>> {
        let Some(contract) = self.lazy_type(id, field).map(str::to_owned) else {
            return Ok(Some(value));
        };
        if matches!(value, V::Undefined | V::Reference(_)) {
            return Ok(Some(value));
        }
        let nullable = contract.starts_with('?');
        let alternatives = contract
            .trim_start_matches('?')
            .split('|')
            .collect::<Vec<_>>();
        if nullable && matches!(value, V::Null) {
            return Ok(Some(value));
        }
        for ty in &alternatives {
            let exact = match (*ty, &value) {
                ("mixed", _)
                | ("null", V::Null)
                | ("int", V::Int(_))
                | ("float", V::Float(_))
                | ("bool", V::Bool(_))
                | ("true", V::Bool(true))
                | ("false", V::Bool(false))
                | ("string", V::Bytes(_))
                | ("array", V::Array(_))
                | ("object", V::Object(_))
                | ("iterable", V::Array(_)) => true,
                ("iterable", V::Object(object)) => {
                    self.is_a(&self.object_class(&V::Object(*object))?, "Traversable")
                }
                (class, V::Object(object)) if self.known(class) => {
                    self.is_a(&self.object_class(&V::Object(*object))?, class)
                }
                // Class aliases, intersections and DNF require the declaration
                // scope, which only the linking compiler currently retains.
                (class, _)
                    if !matches!(
                        class,
                        "mixed"
                            | "null"
                            | "int"
                            | "float"
                            | "bool"
                            | "true"
                            | "false"
                            | "string"
                            | "array"
                            | "object"
                            | "iterable"
                    ) && !self.known(class) =>
                {
                    return Ok(Some(value))
                }
                _ => false,
            };
            if exact {
                return Ok(Some(value));
            }
        }
        if let Some(converted) = self.convert_field_scalar(&alternatives, &value)? {
            return Ok(Some(converted));
        }
        Ok(None)
    }

    pub(super) fn checked_field_value(&mut self, id: ObjectId, field: &str, value: V) -> R<V> {
        if let Some(converted) = self.convert_field(id, field, value.share())? {
            return Ok(converted);
        }
        let contract = self.lazy_type(id, field).ok_or("property type")?.to_owned();
        let class = self.object_class(&V::Object(id))?;
        let kind = match &value {
            V::Object(object) => self.object_class(&V::Object(*object))?,
            V::Int(_) => "int".into(),
            V::Float(_) => "float".into(),
            V::Bool(_) => "bool".into(),
            V::Null => "null".into(),
            other => other.kind().into(),
        };
        self.native_exception(
            "TypeError",
            format!("Cannot assign {kind} to property {class}::${field} of type {contract}"),
        )
    }

    pub(super) fn convert_field_scalar(&mut self, allowed: &[&str], value: &V) -> R<Option<V>> {
        let numeric_string = if let V::Bytes(value) = value {
            std::str::from_utf8(value.as_bytes()).ok().map(str::trim)
        } else {
            None
        };
        if allowed.contains(&"int") {
            let candidate = match value {
                V::Bool(flag) => Some(i64::from(*flag)),
                V::Float(number)
                    if number.is_finite()
                        && *number >= i64::MIN as f64
                        && *number < -(i64::MIN as f64) =>
                {
                    Some(*number as i64)
                }
                V::Bytes(_) => numeric_string.and_then(|raw| raw.parse::<i64>().ok()),
                _ => None,
            };
            if let Some(number) = candidate {
                return Ok(Some(V::Int(number)));
            }
        }
        if allowed.contains(&"float") {
            let candidate = match value {
                V::Int(number) => Some(*number as f64),
                V::Bool(flag) => Some(i64::from(*flag) as f64),
                V::Bytes(_) => numeric_string
                    .and_then(|raw| raw.parse::<f64>().ok())
                    .filter(|value| value.is_finite()),
                _ => None,
            };
            if let Some(number) = candidate {
                return Ok(Some(V::Float(number)));
            }
        }
        if allowed.contains(&"string") {
            if matches!(value, V::Int(_) | V::Bool(_) | V::Float(_)) {
                return Ok(Some(text(&string(value)?)?));
            }
            if let V::Object(object) = value {
                if self.streams.contains_key(object) {
                    return Ok(None);
                }
                let class = self.object_class(&V::Object(*object))?;
                if self.method(&class, "__toString").is_some() {
                    let output = self.dispatch(&Frame::default(), value, "__toString", vec![])?;
                    if matches!(output, V::Bytes(_)) {
                        return Ok(Some(output));
                    }
                }
            }
        }
        if allowed.contains(&"bool") && matches!(value, V::Int(_) | V::Float(_) | V::Bytes(_)) {
            return Ok(Some(V::Bool(yes(value)?)));
        }
        Ok(None)
    }
}
