//! Assignment patterns consume the right side once. Reference entries bind
//! the original element cell and write back resized arrays before assignment.
use super::*;

pub(super) fn pattern(tokens: &Tokens) -> Option<&Tokens> {
    match tokens {
        [group] if group.s() == "[" => Some(group.body()),
        [keyword, group] if keyword.s() == "list" && group.s() == "(" => Some(group.body()),
        _ => None,
    }
}

pub(super) fn references(tokens: &Tokens) -> bool {
    let Some(entries) = pattern(tokens) else {
        return false;
    };
    parts(entries).any(|entry| {
        let target = seek(entry, "=>").map_or(entry, |index| &entry[index + 1..]);
        s(target, 0) == "&" || references(target)
    })
}

fn place(tokens: &Tokens) -> bool {
    if s(tokens, 0).starts_with('$') && tokens.iter().skip(1).all(|token| token.s() == "[") {
        return true;
    }
    tokens.len() >= 3
        && matches!(s(tokens, tokens.len() - 2), "->" | "::")
        && s(tokens, tokens.len() - 1) != "("
}

impl Request {
    pub(super) fn destructure_expression(
        &mut self,
        frame: &mut Frame,
        lhs: &Tokens,
        rhs: &Tokens,
    ) -> R<V> {
        let mut right = rhs;
        while matches!(right, [group] if group.s() == "(") {
            right = right[0].body();
        }
        let mut source = if references(lhs) {
            if place(right) {
                self.bind_argument(frame, right)?
            } else if right.iter().any(|token| token.s() == "(") {
                let value = self.eval_reference(frame, right)?;
                if !matches!(value, V::Reference(_)) {
                    let line = self.call_trace.current_line();
                    if frame.suppression == 0 && self.settings.displays(1 << 3) {
                        super::super::diagnostics::render_at(
                            &mut self.output,
                            OUTPUT_LIMIT,
                            frame.ctx.file.as_os_str().as_encoded_bytes(),
                            line,
                            b"\nNotice: ",
                            &[b"Attempting to set reference to non referenceable value"],
                        )
                        .map_err(|_| "list notice limit")?;
                    }
                }
                value
            } else {
                let line = self.call_trace.current_line();
                self.composition_error(
                    &frame.ctx,
                    line,
                    "Cannot assign reference to non referenceable value".into(),
                )?;
                return Err("list reference source".into());
            }
        } else {
            self.eval(frame, right)?
        };
        let result = self
            .heap
            .dereference(&source)
            .map_err(|_| "list source")?
            .share();
        self.destructure(frame, lhs, &mut source, 0)?;
        Ok(result)
    }

    pub(super) fn destructure(
        &mut self,
        frame: &mut Frame,
        tokens: &Tokens,
        source: &mut V,
        depth: usize,
    ) -> R<()> {
        if depth >= 32 {
            return Err("list nesting limit".into());
        }
        let pattern = pattern(tokens).ok_or("list pattern")?;
        let keyed = parts(pattern).any(|entry| seek(entry, "=>").is_ok());
        for (index, entry) in pattern.split(|token| token.s() == ",").enumerate() {
            if entry.is_empty() {
                continue;
            }
            self.work = self.work.checked_sub(1).ok_or("list work limit")?;
            let (key, target) = if let Ok(arrow) = seek(entry, "=>") {
                (self.eval(frame, &entry[..arrow])?, &entry[arrow + 1..])
            } else if keyed {
                return self.composition_error(
                    &frame.ctx,
                    self.call_trace.current_line(),
                    "Cannot mix keyed and unkeyed array entries in assignments".into(),
                );
            } else {
                (V::Int(index as i64), entry)
            };
            let bind = s(target, 0) == "&";
            let mut value =
                self.destructured_element(frame, source, key, bind || references(target))?;
            if bind {
                let V::Reference(reference) = value else {
                    return Err("missing list reference".into());
                };
                self.assign_list_reference(frame, &target[1..], reference)?;
            } else if super::destructuring::pattern(target).is_some() {
                self.destructure(frame, target, &mut value, depth + 1)?;
            } else {
                let value = self
                    .heap
                    .dereference(&value)
                    .map_err(|_| "list value")?
                    .share();
                self.assign(frame, target, value)?;
            }
        }
        Ok(())
    }

    fn destructured_element(
        &mut self,
        frame: &Frame,
        source: &mut V,
        index: V,
        reference: bool,
    ) -> R<V> {
        let value = self
            .heap
            .dereference(source)
            .map_err(|_| "list source reference")?
            .share();
        if let V::Object(_) = value {
            let class = self.object_class(&value)?;
            if !self.is_a(&class, "ArrayAccess") {
                return self.raise_error(format!("Cannot use object of type {class} as array"));
            }
            let selected = self.dispatch_scope(
                frame,
                &value,
                "offsetGet",
                vec![index],
                false,
                None,
                None,
                None,
                reference,
            )?;
            if !reference || matches!(selected, V::Reference(_)) {
                return Ok(selected);
            }
            if frame.suppression == 0 && self.settings.displays(1 << 3) {
                super::super::diagnostics::render_at(
                    &mut self.output,
                    OUTPUT_LIMIT,
                    frame.ctx.file.as_os_str().as_encoded_bytes(),
                    self.call_trace.current_line(),
                    b"\nNotice: ",
                    &[format!(
                        "Indirect modification of overloaded element of {class} has no effect"
                    )
                    .as_bytes()],
                )
                .map_err(|_| "list notice limit")?;
            }
            return self
                .heap
                .reference_for(&selected)
                .map(V::Reference)
                .map_err(|_| "list temporary reference".into());
        }
        if reference && matches!(value, V::Bytes(_)) {
            return self.raise_error("Cannot create references to/from string offsets".into());
        }
        let V::Array(mut array) = value else {
            return if reference {
                self.heap
                    .reference_for(&V::Null)
                    .map(V::Reference)
                    .map_err(|_| "list temporary reference".into())
            } else {
                Ok(V::Null)
            };
        };
        let key = super::key(&index)?;
        if !reference {
            if let Some(value) = array.get(&key) {
                return Ok(value.share());
            }
            let label = if let Some(number) = key.as_int() {
                number.to_string()
            } else {
                let bytes = key.as_bytes().unwrap_or(b"");
                format!("\"{}\"", String::from_utf8_lossy(bytes))
            };
            self.unit_warning(frame, None, &format!("Undefined array key {label}"))?;
            return Ok(V::Null);
        }
        let cell = self
            .heap
            .reference_for(array.get(&key).unwrap_or(&V::Null))
            .map_err(|_| "list reference")?;
        array
            .set(key, V::Reference(cell))
            .map_err(|_| "list array assignment")?;
        let changed = V::Array(array);
        if let V::Reference(parent) = source {
            self.heap
                .assign_reference(*parent, &changed)
                .map_err(|_| "list source assignment")?;
        } else {
            *source = changed;
        }
        Ok(V::Reference(cell))
    }
}
