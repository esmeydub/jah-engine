//! Native key validation for identity-based maps and weak references.
use super::*;

pub(super) fn rejects_dynamic_properties(class: &str) -> bool {
    class.eq_ignore_ascii_case("WeakMap") || class.eq_ignore_ascii_case("WeakReference")
}

impl Request {
    pub(super) fn reject_weak_reference_constructor<T>(&mut self, object: ObjectId) -> R<T> {
        let mut scope = Context::default();
        scope.class = "WeakReference".into();
        scope.function = "__construct".into();
        scope.method = "WeakReference::__construct".into();
        self.call_trace.enter(&scope, Some(object), Rc::from([]))?;
        let result = self.raise_error(
            "Direct instantiation of WeakReference is not allowed, use WeakReference::create instead".into(),
        );
        self.call_trace.leave();
        result
    }

    pub(super) fn map_write_offset(
        &mut self,
        frame: &mut Frame,
        target: &V,
        tokens: &Tokens,
    ) -> R<V> {
        if !tokens.is_empty() {
            return self.eval(frame, tokens);
        }
        if self.object_class(target)?.eq_ignore_ascii_case("WeakMap") {
            return self.raise_error("Cannot append to WeakMap".into());
        }
        Ok(V::Null)
    }

    pub(super) fn call_object_map(
        &mut self,
        owner: ObjectId,
        class: &str,
        name: &str,
        args: &[V],
    ) -> R<V> {
        let weak = class.eq_ignore_ascii_case("WeakMap");
        let method = name.to_ascii_lowercase();
        if method == "count" {
            return Ok(V::Int(self.object_maps[&owner].len() as i64));
        }
        if !matches!(
            method.as_str(),
            "offsetget" | "offsetexists" | "offsetset" | "offsetunset"
        ) && (weak || !matches!(method.as_str(), "contains" | "attach" | "detach"))
        {
            return self.raise_error(format!("Call to undefined method {class}::{name}()"));
        }
        let Some(value) = args.first() else {
            return self.native_exception(
                "ArgumentCountError",
                format!("{class}::{name}() expects at least 1 argument, 0 given"),
            );
        };
        let id = match value {
            V::Object(id) if self.resource(value).is_none() => *id,
            _ if weak => {
                return self.native_exception("TypeError", "WeakMap key must be an object".into())
            }
            _ => {
                let kind = self.value_type(value)?;
                return self.native_exception(
                    "TypeError",
                    format!(
                    "{class}::{name}(): Argument #1 ($object) must be of type object, {kind} given",
                ),
                );
            }
        };
        let map = self
            .object_maps
            .get_mut(&owner)
            .ok_or("missing object map")?;
        match method.as_str() {
            "offsetget" => {
                if let Some(value) = map.get(id) {
                    return Ok(value.share());
                }
                if weak {
                    let key_class = self.object_class(value)?;
                    let handle = self
                        .heap
                        .object_display_handle(id)
                        .map_err(|_| "weak map key handle")?;
                    self.raise_error(format!(
                        "Object {key_class}#{handle} not contained in WeakMap"
                    ))
                } else {
                    self.native_exception("UnexpectedValueException", "Object not found".into())
                }
            }
            "offsetexists" | "contains" => {
                let value = map.get(id).map(V::share);
                let exists = match value {
                    None => false,
                    Some(value) if weak => {
                        !matches!(self.dynamic_return(value)?, V::Null | V::Undefined)
                    }
                    Some(_) => true,
                };
                Ok(V::Bool(exists))
            }
            "offsetset" | "attach" => {
                let value = args.get(1).map_or(V::Null, V::share);
                match (map.get(id), &value) {
                    (Some(V::Reference(cell)), value) if !matches!(value, V::Reference(_)) => {
                        let cell = *cell;
                        self.assign_tracked_reference(cell, value)?;
                    }
                    _ => map.set(id, value)?,
                }
                Ok(V::Null)
            }
            "offsetunset" | "detach" => {
                map.remove(id);
                Ok(V::Null)
            }
            _ => unreachable!("validated object map operation"),
        }
    }
}
