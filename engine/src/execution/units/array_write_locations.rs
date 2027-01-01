//! Resolve nested array write locations, including append dimensions.
use super::expr::{Access, Place};
use super::*;

type Path = Vec<Option<V>>;

#[derive(Clone, Copy)]
enum LeafOperation<'a> {
    Materialize,
    Replace(&'a V),
    Update(ElementUpdate<'a>),
}

#[derive(Clone, Copy)]
pub(super) enum ElementUpdate<'a> {
    Compound(&'a str, &'a V),
    Increment { increment: bool, prefix: bool },
}

impl ElementUpdate<'_> {
    fn apply(self, request: &mut Request, frame: &Frame, lhs: V) -> R<(V, V)> {
        let value = match self {
            Self::Compound(".=", rhs) => request.concat_values(frame, lhs.share(), rhs.share())?,
            Self::Compound(operator, rhs) => request.binary_value(frame, operator.trim_end_matches('='), &lhs, rhs)?,
            Self::Increment { increment, .. } => request.update_number(frame, &lhs, increment)?,
        };
        let output = if matches!(self, Self::Increment { prefix: false, .. }) {
            lhs
        } else {
            value.share()
        };
        Ok((value, output))
    }

    fn string_error(self) -> &'static str {
        match self {
            Self::Compound(..) => "Cannot use assign-op operators with string offsets",
            Self::Increment { .. } => "Cannot increment/decrement string offsets",
        }
    }
}

struct PathResult {
    value: R<V>,
    changed: bool,
}

impl PathResult {
    fn ready(value: V, changed: bool) -> Self {
        Self { value: Ok(value), changed }
    }
}

pub(super) struct ArrayPropertyReceiver {
    variable: String,
    path: Path,
}

impl ArrayPropertyReceiver {
    pub(super) fn read(&self, request: &mut Request, frame: &mut Frame) -> R<V> {
        let mut root = request.read_variable_mode(frame, &self.variable, Access::Coalesce)?;
        let result = request.array_element_path(frame, &mut root, &self.path, LeafOperation::Materialize)?;
        if result.changed {
            request.store_place(frame, Place::Var(self.variable.clone()), root)?;
        }
        result.value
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
    ) -> R<V> {
        self.array_element_path(frame, root, path, LeafOperation::Replace(value))?.value
    }

    pub(super) fn update_array_elements(
        &mut self, frame: &Frame, root: &mut V, path: &[Option<V>], update: ElementUpdate<'_>,
    ) -> R<V> {
        self.array_element_path(frame, root, path, LeafOperation::Update(update))?.value
    }

    fn array_element_path(
        &mut self, frame: &Frame, root: &mut V, path: &[Option<V>], operation: LeafOperation<'_>,
    ) -> R<PathResult> {
        self.work = self.work.checked_sub(1).ok_or("array path work")?;
        if let V::Reference(cell) = *root {
            if let (true, LeafOperation::Replace(replacement @ V::Reference(_))) = (path.is_empty(), operation) {
                *root = replacement.share();
                return Ok(PathResult::ready(self.dynamic_return(root.share())?, true));
            }
            let mut value = self.dynamic_return(V::Reference(cell))?;
            let result = self.array_element_path(frame, &mut value, path, operation)?;
            if result.changed {
                self.assign_tracked_reference(cell, &value)?;
            }
            return Ok(PathResult { changed: false, ..result });
        }

        let Some((key, rest)) = path.split_first() else {
            return Ok(match operation {
                LeafOperation::Materialize => PathResult::ready(root.share(), false),
                LeafOperation::Replace(value) => {
                    *root = value.share();
                    PathResult::ready(root.share(), true)
                }
                LeafOperation::Update(update) => {
                    match update.apply(self, frame, root.share()) {
                        Ok((value, output)) => {
                            *root = value;
                            PathResult::ready(output, true)
                        }
                        Err(error) => PathResult { value: Err(error), changed: false },
                    }
                }
            });
        };
        if matches!(root, V::Object(_)) {
            return self.overloaded_array_element_path(frame, root, key.as_ref(), rest, operation);
        }
        if let V::Bytes(bytes) = root {
            return match operation {
                LeafOperation::Update(update) => self.raise_error(update.string_error().into()),
                LeafOperation::Materialize => self.raise_error("Cannot use string offset as an object".into()),
                LeafOperation::Replace(value) => {
                    if !rest.is_empty() {
                        return self.raise_error("Cannot use string offset as an array".into());
                    }
                    let Some(key) = key else {
                        return self.raise_error("[] operator not supported for strings".into());
                    };
                    let (updated, assigned) = self.write_string_offset(frame, bytes.share(), key, value.share())?;
                    let changed = updated.is_some();
                    if let Some(bytes) = updated {
                        *root = V::Bytes(bytes);
                    }
                    Ok(PathResult::ready(assigned, changed))
                }
            };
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
            return self.raise_error("Cannot use a scalar value as an array".into());
        };
        let original = key.as_ref().and_then(|key| array.get(key));
        let mut child = original.map_or(V::Null, V::share);
        let inserted = original.is_none();
        if inserted && matches!(operation, LeafOperation::Update(_)) {
            if let Some(key) = &key {
                self.warn_undefined_array_key(frame, key)?;
            }
        }
        let result = self.array_element_path(frame, &mut child, rest, operation)?;
        if let Some(key) = key {
            if result.changed || inserted {
                array.set(key, child).map_err(|_| "array path write")?;
            }
        } else {
            array.append(child).map_err(|_| "array path append")?;
        }
        Ok(PathResult { changed: new_array || inserted || result.changed, ..result })
    }
    fn overloaded_array_element_path(
        &mut self, frame: &Frame, object: &V, key: Option<&V>, rest: &[Option<V>],
        operation: LeafOperation<'_>,
    ) -> R<PathResult> {
        let class = self.object_class(object)?;
        if !self.is_a(&class, "ArrayAccess") {
            return self.raise_error(format!("Cannot use object of type {class} as array"));
        }
        if key.is_none() && class.eq_ignore_ascii_case("WeakMap") {
            return self.raise_error("Cannot append to WeakMap".into());
        }
        let offset = key.map_or(V::Null, V::share);
        if rest.is_empty() {
            let result = match operation {
                LeafOperation::Materialize => None,
                LeafOperation::Replace(value) => Some((value.share(), value.share())),
                LeafOperation::Update(update) => {
                    let lhs = self.dispatch(frame, object, "offsetGet", vec![offset.share()])?;
                    let lhs = self.dynamic_return(lhs)?;
                    Some(update.apply(self, frame, lhs)?)
                }
            };
            if let Some((value, output)) = result {
                self.dispatch(frame, object, "offsetSet", vec![offset, value])?;
                return Ok(PathResult::ready(output, false));
            }
        }
        let mut child = self.dispatch_scope(
            frame, object, "offsetGet", vec![offset], false, None, None, None, true,
        )?;
        if !matches!(child, V::Object(_) | V::Reference(_)) {
            self.unit_notice(frame,
                &format!("Indirect modification of overloaded element of {class} has no effect"),
            )?;
        }
        let result = self.array_element_path(frame, &mut child, rest, operation)?;
        Ok(PathResult { changed: false, ..result })
    }

}
