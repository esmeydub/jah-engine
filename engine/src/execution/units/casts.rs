//! Conversions that need request objects, resources or the PHP error handler.
use super::*;
use crate::execution::CastKind;

impl Request {
    pub(super) fn concat_values(&mut self, frame: &Frame, mut left: V, mut right: V) -> R<V> {
        if matches!(left, V::Object(_) | V::Array(_)) {
            left = self.cast_value(frame, "string", left)?;
        }
        if matches!(right, V::Object(_) | V::Array(_)) {
            right = self.cast_value(frame, "string", right)?;
        }
        let precision = self.settings.precision();
        if precision != 14 && (matches!(left, V::Float(_)) || matches!(right, V::Float(_))) {
            super::super::scalar_cast::concat_precision(&left, &right, OUTPUT_LIMIT, &mut self.work, precision)
                .map_err(|error| format!("concatenation {error:?}"))
        } else {
            super::expr::binary(".", &left, &right)
        }
    }

    pub(super) fn native_string_argument(
        &mut self,
        frame: &Frame,
        operation: &str,
        parameter: &str,
        value: &V,
        line: Option<u32>,
    ) -> R<ByteString> {
        if let V::Bytes(value) = value {
            return Ok(value.share());
        }
        let strict = self.call_trace.scope_strict(&frame.ctx);
        let accepted = match value {
            V::Object(_) if !strict && self.resource(value).is_none() => {
                let class = self.object_class(value)?;
                self.has_string_conversion(value, &class)
            }
            V::Float(_) | V::Int(_) | V::Bool(_) | V::Null => !strict,
            _ => false,
        };
        if !accepted {
            let actual = self.value_type(value)?;
            return self.native_exception("TypeError", format!(
                "{operation}(): Argument #1 (${parameter}) must be of type string, {actual} given",
            ));
        }
        if matches!(value, V::Null) {
            self.unit_deprecation_at(frame, line, &format!(
                "{operation}(): Passing null to parameter #1 (${parameter}) of type string is deprecated",
            ))?;
        }
        match self.cast_value(frame, "string", value.share())? {
            V::Bytes(value) => Ok(value),
            _ => Err("string parameter conversion".into()),
        }
    }

    fn has_string_conversion(&self, value: &V, class: &str) -> bool {
        matches!(value, V::Object(id) if self.reflected_types.contains_key(id)
            || self.reflections.contains_key(id) || self.reflected_classes.contains_key(id))
            || self.is_a(class, "Throwable")
            || self.method(class, "__toString").is_some()
    }

    pub(super) fn cast_value(&mut self, frame: &Frame, kind: &str, value: V) -> R<V> {
        let resource = self.resource(&value);
        match kind {
            "bool" | "boolean" => return Ok(V::Bool(yes(&value)?)),
            "null" => return Ok(V::Null),
            "resource" => {
                return self
                    .native_exception("ValueError", "Cannot convert to resource type".into())
            }
            "array" => {
                return match value {
                    V::Array(_) => Ok(value),
                    V::Object(id) if resource.is_none() => {
                        self.mangled_object_vars(frame, id, true)
                    }
                    V::Null => self.list(&[]),
                    _ => self.list(&[value]),
                }
            }
            "object" => {
                if matches!(value, V::Object(_)) && resource.is_none() {
                    return Ok(value);
                }
                let V::Object(id) = self.new_object("stdClass", vec![])? else {
                    return Err("object cast".into());
                };
                match value {
                    V::Array(_) => {
                        for (key, value) in values(&value)? {
                            self.write_field(frame, id, &string(&key)?, value)?;
                        }
                    }
                    V::Null => {}
                    value => self.write_field(frame, id, "scalar", value)?,
                }
                return Ok(V::Object(id));
            }
            _ => {}
        }
        let kind = match kind {
            "int" | "integer" => CastKind::Int,
            "double" | "float" => CastKind::Float,
            "string" => CastKind::String,
            _ => {
                return self.native_exception(
                    "ValueError",
                    "settype(): Argument #2 ($type) must be a valid type".into(),
                )
            }
        };
        let input = if let Some((number, _)) = resource {
            if matches!(kind, CastKind::String) {
                return text(&format!("Resource id #{number}"));
            }
            V::Int(number)
        } else {
            match &value {
                V::Object(_) => {
                    let class = self.object_class(&value)?;
                    if matches!(kind, CastKind::String) {
                        if !self.has_string_conversion(&value, &class) {
                            return self.raise_error(format!(
                                "Object of class {class} could not be converted to string"
                            ));
                        }
                        let result = self.dispatch(frame, &value, "__toString", vec![])?;
                        if matches!(result, V::Bytes(_)) {
                            return Ok(result);
                        }
                        return Err("non-string conversion".into());
                    }
                    let label = if matches!(kind, CastKind::Float) {
                        "float"
                    } else {
                        "int"
                    };
                    self.unit_warning(
                        frame,
                        None,
                        &format!("Object of class {class} could not be converted to {label}"),
                    )?;
                    V::Int(1)
                }
                V::Array(_) if matches!(kind, CastKind::String) => {
                    self.unit_warning(frame, None, "Array to string conversion")?;
                    return text("Array");
                }
                _ => value,
            }
        };
        super::super::scalar_cast::apply_precision(kind, &input, OUTPUT_LIMIT, &mut self.work, self.settings.precision())
            .map_err(|err| format!("scalar cast {err:?}"))
    }

    pub(super) fn set_type(&mut self, frame: &mut Frame, args: &Tokens) -> R<V> {
        let mut args = parts(args);
        let target = args.next().ok_or("settype value")?;
        let ty = args
            .next()
            .filter(|_| args.next().is_none())
            .ok_or("settype type")?;
        let V::Reference(cell) = self.bind_argument(frame, target)? else {
            return Err("settype reference".into());
        };
        let ty = string(&self.eval(frame, ty)?)?.to_ascii_lowercase();
        let current = self
            .heap
            .dereference(&V::Reference(cell))
            .map_err(|_| "settype reference")?
            .share();
        let changed = self.cast_value(frame, &ty, current)?;
        self.assign_tracked_reference(cell, &changed)?;
        Ok(V::Bool(true))
    }
}
