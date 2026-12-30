//! Resolve nested array write locations, including append dimensions.
use super::expr::{Access, Place};
use super::*;

type Path = Vec<Option<V>>;

pub(super) struct ArrayPropertyReceiver {
    variable: String,
    path: Path,
}

impl ArrayPropertyReceiver {
    pub(super) fn read(&self, request: &mut Request, frame: &mut Frame) -> R<V> {
        let mut root = request.read_variable_mode(frame, &self.variable, Access::Coalesce)?;
        let (value, changed) = request.array_element_path(frame, &mut root, &self.path, None)?;
        if changed {
            request.store_place(frame, Place::Var(self.variable.clone()), root)?;
        }
        Ok(value)
    }
}

impl Request {
    pub(super) fn array_property_receiver(
        &mut self, frame: &mut Frame, tokens: &Tokens,
    ) -> R<Option<ArrayPropertyReceiver>> {
        let [variable, dimensions @ ..] = tokens else { return Ok(None); };
        if !variable.s().starts_with('$') || dimensions.is_empty()
            || dimensions.iter().any(|dimension| dimension.s() != "[")
        {
            return Ok(None);
        }
        let variable = self.variable_name(frame, variable, false)?;
        if matches!(variable.as_str(), "$this" | "$GLOBALS") {
            return Ok(None);
        }
        let path = self.capture_array_keys(frame, dimensions)?;
        Ok(Some(ArrayPropertyReceiver { variable, path }))
    }

    pub(super) fn capture_array_keys(&mut self, frame: &mut Frame, dimensions: &Tokens) -> R<Path> {
        if dimensions.len() > 32 {
            return Err("index depth".into());
        }
        dimensions.iter().map(|dimension| {
            if dimension.body().is_empty() {
                return Ok(None);
            }
            self.eval(frame, dimension.body()).map(Some)
        }).collect()
    }

    pub(super) fn write_array_elements(
        &mut self, frame: &Frame, root: &mut V, path: &[Option<V>], value: &V,
    ) -> R<()> {
        self.array_element_path(frame, root, path, Some(value)).map(|_| ())
    }

    fn array_element_path(
        &mut self, frame: &Frame, root: &mut V, path: &[Option<V>], replacement: Option<&V>,
    ) -> R<(V, bool)> {
        self.work = self.work.checked_sub(1).ok_or("array path work")?;
        if let V::Reference(cell) = *root {
            if path.is_empty() && replacement.is_some_and(|value| matches!(value, V::Reference(_))) {
                *root = replacement.ok_or("array cell")?.share();
                return Ok((self.dynamic_return(root.share())?, true));
            }
            let mut value = self.dynamic_return(V::Reference(cell))?;
            let (leaf, changed) = self.array_element_path(frame, &mut value, path, replacement)?;
            if changed {
                self.assign_tracked_reference(cell, &value)?;
            }
            return Ok((leaf, false));
        }

        let Some((key, rest)) = path.split_first() else {
            if let Some(replacement) = replacement {
                *root = replacement.share();
            }
            return Ok((root.share(), replacement.is_some()));
        };
        if matches!(root, V::Object(_)) {
            return self.overloaded_array_element_path(frame, root, key.as_ref(), rest, replacement);
        }
        let key = key.as_ref().map(|value| self.array_key(frame, value)).transpose()?;
        let new_array = matches!(root, V::Undefined | V::Null | V::Bool(false));
        if new_array {
            if matches!(root, V::Bool(false)) {
                self.false_array_deprecation(frame)?;
            }
            *root = V::Array(self.array());
        }
        let V::Array(array) = root else {
            if replacement.is_none() && matches!(root, V::Bytes(_)) {
                return self.raise_error("Cannot use string offset as an object".into());
            }
            return self.raise_error("Cannot use a scalar value as an array".into());
        };
        let original = key.as_ref().and_then(|key| array.get(key));
        let mut child = original.map_or(V::Null, V::share);
        let inserted = original.is_none();
        let (leaf, changed) = self.array_element_path(frame, &mut child, rest, replacement)?;
        if let Some(key) = key {
            if changed || inserted {
                array.set(key, child).map_err(|_| "array path write")?;
            }
        } else {
            array.append(child).map_err(|_| "array path append")?;
        }
        Ok((leaf, new_array || inserted || changed))
    }
    fn overloaded_array_element_path(
        &mut self, frame: &Frame, object: &V, key: Option<&V>, rest: &[Option<V>],
        replacement: Option<&V>,
    ) -> R<(V, bool)> {
        let class = self.object_class(object)?;
        if !self.is_a(&class, "ArrayAccess") {
            return self.raise_error(format!("Cannot use object of type {class} as array"));
        }
        if key.is_none() && class.eq_ignore_ascii_case("WeakMap") {
            return self.raise_error("Cannot append to WeakMap".into());
        }
        let offset = key.map_or(V::Null, V::share);
        if let Some(replacement) = replacement.filter(|_| rest.is_empty()) {
            self.dispatch(frame, object, "offsetSet", vec![offset, replacement.share()])?;
            return Ok((replacement.share(), false));
        }
        let mut child = self.dispatch_scope(
            frame, object, "offsetGet", vec![offset], false, None, None, None, true,
        )?;
        if !matches!(child, V::Object(_) | V::Reference(_)) {
            self.unit_notice(frame,
                &format!("Indirect modification of overloaded element of {class} has no effect"),
            )?;
        }
        let (leaf, _) = self.array_element_path(frame, &mut child, rest, replacement)?;
        Ok((leaf, false))
    }

}
