//! Keep computed member names and dimension keys across a coalescing write.
//! A named receiver is read again after the right operand runs.
use super::*;
use super::expr::{Access, Place};

enum Receiver {
    Variable(String),
    Temporary(V),
}

impl Receiver {
    fn read(&self, request: &mut Request, frame: &Frame) -> R<V> {
        match self {
            Self::Variable(name) => request.read_variable(frame, name),
            Self::Temporary(value) => Ok(value.share()),
        }
    }
}

impl Request {
    fn coalesce_receiver(&mut self, frame: &mut Frame, source: &Tokens, static_access: bool) -> R<Receiver> {
        if let [item] = source {
            if item.s().starts_with('$') {
                return self.variable_name(frame, item, false).map(Receiver::Variable);
            }
        }
        if static_access {
            self.target(frame, source).map(Receiver::Temporary)
        } else {
            self.eval(frame, source).map(Receiver::Temporary)
        }
    }

    pub(super) fn coalesce_location(&mut self, frame: &mut Frame, lhs: &Tokens, rhs: &Tokens) -> R<Option<V>> {
        match lhs {
            [variable, dimensions @ ..] if variable.s().starts_with('$')
                && dimensions.iter().all(|token| token.s() == "[" && !token.body().is_empty()) =>
            {
                let name = self.variable_name(frame, variable, false)?;
                if name == "$this" || name == "$GLOBALS" { return Ok(None); }
                self.coalesce_dimensions(frame, name, dimensions, rhs).map(Some)
            }
            [head @ .., operator, member] if matches!(operator.s(), "->" | "::")
                && !head.is_empty() && !matches!(member.s(), "[" | "(") =>
            {
                let static_access = operator.s() == "::";
                if static_access && !member.s().starts_with('$') { return Ok(None); }
                let receiver = self.coalesce_receiver(frame, head, static_access)?;
                let initial = receiver.read(self, frame)?;
                if static_access {
                    let name = self.static_field_name(frame, member)?;
                    let class = self.static_class(&initial)?;
                    let current = match self.static_owner(frame, &class, &name, false) {
                        Ok(owner) => self.read_static(&owner, &name, false)?,
                        Err(error) if matches!(error.as_str(), "private static field" | "protected static field")
                            || error.starts_with("unknown static ") => V::Null,
                        Err(error) => return Err(error),
                    };
                    if !matches!(current, V::Null) { return Ok(Some(current)); }
                    let value = self.eval(frame, rhs)?;
                    let target = receiver.read(self, frame)?;
                    let class = self.static_class(&target)?;
                    let owner = self.static_owner(frame, &class, &name, false)?;
                    return self.write_static(frame, &owner, &name, value).map(Some);
                }
                let name = self.field_name(frame, member)?;
                if let V::Object(object) = initial {
                    let current = self.property(frame, object, &name, Access::Coalesce, true)?;
                    let current = self.dynamic_return(current)?;
                    if !matches!(current, V::Null | V::Undefined) { return Ok(Some(current)); }
                }
                let value = self.eval(frame, rhs)?;
                let target = receiver.read(self, frame)?;
                let V::Object(object) = target else {
                    let kind = self.value_type(&target)?;
                    return self.raise_error(format!("Attempt to assign property \"{name}\" on {kind}"));
                };
                self.store_place(frame, Place::Property(object, name), value.share())?;
                Ok(Some(value))
            }
            _ => Ok(None),
        }
    }

    fn coalesce_dimensions(&mut self, frame: &mut Frame, name: String, dimensions: &Tokens, rhs: &Tokens) -> R<V> {
        let mut current = self.read_variable_mode(frame, &name, Access::Coalesce)?;
        let mut offsets = Vec::new();
        for dimension in dimensions {
            let offset = self.eval(frame, dimension.body())?;
            if matches!(current, V::Object(_)) && self.is_a(&self.object_class(&current)?, "ArrayAccess") {
                current = if yes(&self.dispatch(frame, &current, "offsetExists", vec![offset.share()])?)? {
                    self.dispatch(frame, &current, "offsetGet", vec![offset.share()])?
                } else {
                    V::Null
                };
            } else if !matches!(current, V::Null | V::Undefined) {
                current = self.read_offset(frame, &current, &offset, Access::Coalesce)?;
            }
            current = self.dynamic_return(current)?;
            offsets.push(offset);
        }
        if !matches!(current, V::Null | V::Undefined) { return Ok(current); }
        let value = self.eval(frame, rhs)?;
        let place = Place::Var(name.clone());
        if offsets.is_empty() {
            self.store_place(frame, place, value.share())?;
            return Ok(value);
        }
        let mut root = self.read_variable_mode(frame, &name, Access::Coalesce)?;
        if matches!(root, V::Object(_)) {
            return self.coalesce_object_offsets(frame, root, offsets, value);
        }
        let mut keys = offsets.iter().map(|offset| self.array_key(frame, offset)).collect::<R<Vec<_>>>()?;
        let last = keys.pop();
        if let Some(cell) = super::aliases::leaf(&self.heap, &root, &keys, last.as_ref()) {
            self.assign_tracked_reference(cell, &value)?;
        } else {
            if super::super::array_path::false_on_write_path(&root, &keys) {
                self.false_array_deprecation(frame)?;
            }
            super::super::set_array_value(&mut root, &keys, last, value.share(), self.mode)
                .map_err(|error| format!("array assignment {error:?}"))?;
            self.store_place(frame, place, root)?;
        }
        Ok(value)
    }

    fn coalesce_object_offsets(&mut self, frame: &Frame, mut receiver: V, mut offsets: Vec<V>, value: V) -> R<V> {
        let last = offsets.pop().ok_or("coalescing offset")?;
        for key in offsets {
            if !matches!(receiver, V::Object(_)) || !self.is_a(&self.object_class(&receiver)?, "ArrayAccess") {
                return Err("indirect modification".into());
            }
            receiver = self.dispatch(frame, &receiver, "offsetGet", vec![key])?;
        }
        if !matches!(receiver, V::Object(_)) || !self.is_a(&self.object_class(&receiver)?, "ArrayAccess") {
            return Err("indirect offset write".into());
        }
        self.dispatch(frame, &receiver, "offsetSet", vec![last, value.share()])?;
        Ok(value)
    }
}
