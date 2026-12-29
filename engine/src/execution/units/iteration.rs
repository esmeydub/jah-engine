//! Per-frame positions. Mutations move all active loops over a local array.
use super::super::{diagnostics, sequence, Sequence};
use super::{bytes, control, generators, key, s, seek, string, values, yes, Flow, Frame, Request, Tokens, OUTPUT_LIMIT, R, T, V};
use crate::{ini::Settings, ObjectId};

#[derive(Default)]
pub(super) struct Positions(Vec<(String, usize)>);
impl Positions {
    pub(super) fn active(&self, name: &str) -> bool {
        self.0.iter().any(|(n, _)| n == name)
    }
    pub(super) fn edit(&mut self, name: &str, start: usize, removed: usize, inserted: usize) {
        for (n, next) in &mut self.0 {
            if n == name && *next > start {
                *next = start + inserted + (*next - start).saturating_sub(removed);
            }
        }
    }
    pub(super) fn sequence(&mut self, name: &str, op: Sequence, args: &[V]) -> R<()> {
        if !self.active(name) {
            return Ok(());
        }
        let V::Array(a) = &args[0] else { return Ok(()) };
        match op {
            Sequence::Pop if !a.is_empty() => self.edit(name, a.len() - 1, 1, 0),
            Sequence::Shift => self.edit(name, 0, 1, 0),
            Sequence::Unshift => self.edit(name, 0, 0, args.len() - 1),
            Sequence::Splice => {
                let V::Int(offset) = args[1] else {
                    return Err("splice offset".into());
                };
                let span =
                    sequence::window(a.len(), offset, args.get(2)).map_err(|_| "splice range")?;
                let count = match args.get(3) {
                    None | Some(V::Null) => 0,
                    Some(V::Array(items)) => items.len(),
                    _ => 1,
                };
                // A splice relocates positions while rebuilding the suffix.
                // In a growing table a moved position can be visited again.
                for (n, next) in &mut self.0 {
                    if n != name || *next < span.start {
                        continue;
                    }
                    if span.end == a.len() {
                        *next = (*next).min(span.start + count);
                        continue;
                    }
                    let source = (*next).max(span.end);
                    if source >= a.len() {
                        continue;
                    }
                    *next = if count > span.len() {
                        let step = count - span.len();
                        source + ((a.len() - source).div_ceil(step)) * step
                    } else {
                        source - span.len() + count
                    };
                }
            }
            _ => {}
        }
        Ok(())
    }
}
impl Request {
    pub(super) fn run_loop(
        &mut self,
        f: &mut Frame,
        keyword: &T,
        h: &Tokens,
        body: &Tokens,
    ) -> R<Flow> {
        if keyword.s() == "while" {
            while yes(&self.eval(f, h)?)? {
                match self.block(f, body)? {
                    Flow::Break => break,
                    v @ (Flow::Return(_) | Flow::Jump(_)) => return Ok(v),
                    _ => {}
                }
            }
            return Ok(Flow::Next);
        }
        let j = seek(h, "as")?;
        let dest = &h[j + 1..];
        let target = seek(dest, "=>").map_or(dest, |index| &dest[index + 1..]);
        let by_ref = s(target, 0) == "&" || super::destructuring::references(target);
        let name = s(h, 0);
        if by_ref
            && j == 1
            && name.starts_with('$')
            && !name.starts_with("$$")
            && f.vars.get(name).is_some_and(|value| {
                self.heap.dereference(value).is_ok_and(|value| !matches!(value,V::Object(_)))
            })
        {
            f.live.0.push((name.into(), 0));
            let result = self.live_loop(f, name, keyword, dest, body);
            f.live.0.pop();
            return result;
        }
        let mut cursor = self.foreach_cursor(f, &h[..j], dest)?;
        while let Some(pair) = self.pull_foreach(f, keyword, &mut cursor)? {
            self.bind_iteration(f, dest, pair)?;
            match self.block(f, body)? {
                Flow::Break => break,
                v @ (Flow::Return(_) | Flow::Jump(_)) => return Ok(v),
                _ => {}
            }
        }
        Ok(Flow::Next)
    }
    pub(super) fn foreach_cursor(&mut self, frame: &mut Frame, source: &Tokens, destination: &Tokens) -> R<generators::Cursor> {
        let value = self.eval(frame, source)?;
        if !matches!(value, V::Array(_) | V::Object(_)) {
            let kind = self.value_type(&value)?;
            self.unit_warning(frame, source.first().and_then(T::source_line), &format!(
                "foreach() argument must be of type array|object, {kind} given",
            ))?;
            return self.cursor(V::Array(self.array()), false);
        }
        let target = seek(destination, "=>").map_or(destination, |index| &destination[index + 1..]);
        let by_reference = s(target, 0) == "&" || super::destructuring::references(target);
        if let V::Object(object) = &value {
            if self.has_iteration_hooks(*object) {
                let class = self.object_class(&value)?;
                if !self.is_a(&class, "Traversable") {
                    return self.property_cursor(frame, *object, by_reference)
                        .map(|cursor| generators::Cursor::Properties(Box::new(cursor)));
                }
            }
        }
        if !by_reference {
            return self.cursor(value, false);
        }
        if let V::Object(id) = value {
            let class = self.object_class(&V::Object(id))?;
            if !self.is_a(&class, "Traversable") {
                return self.foreach_object_fields(frame, id);
            }
            let mut cursor = self.cursor(V::Object(id), false)?;
            if let generators::Cursor::Object(V::Object(id), _, _, reference) = &mut cursor {
                let class = self.object_class(&V::Object(*id))?;
                if class.eq_ignore_ascii_case("Generator") {
                    if !self.generators.get(id).is_some_and(|generator| generator.yields_reference) {
                        return self.native_exception("Exception",
                            "You can only iterate a generator by-reference if it declared that it yields by-reference".into());
                    }
                } else if self.has_object_iterator(*id) {
                    *reference = true;
                } else if class.eq_ignore_ascii_case("ArrayIterator") {
                    let Some((items, _)) = self.iterators.get_mut(id) else {
                        return Err("foreach ArrayIterator".into());
                    };
                    for (_, value) in items {
                        *value = V::Reference(self.heap.reference_for(value).map_err(|_| "iterator reference")?);
                    }
                } else {
                    return self.raise_error("An iterator cannot be used with foreach by reference".into());
                }
                return Ok(cursor);
            }
            return self.raise_error("An iterator cannot be used with foreach by reference".into());
        }
        let mut items = self.array();
        for (key_value, value) in values(&value)? {
            let id = self.heap.reference_for(&value).map_err(|_| "foreach reference")?;
            items.set(key(&key_value)?, V::Reference(id)).map_err(|_| "foreach slot")?;
        }
        let bound = V::Array(items);
        let variable = s(source, 0).starts_with('$') && source[1..].iter().all(|token| token.s() == "[");
        let property = matches!(source, [receiver, member, name] if receiver.s().starts_with('$') && member.s() == "->" && control::label(name.s()));
        if variable || property {
            self.assign(frame, source, bound.share())?;
        }
        self.cursor(bound, false)
    }

    fn foreach_object_fields(&mut self, frame: &Frame, object: ObjectId) -> R<generators::Cursor> {
        let object = self.initialize_lazy(object)?;
        let class = self.object_class(&V::Object(object))?;
        let snapshot = self.mangled_object_vars(frame, object, false)?;
        let mut entries = Vec::new();
        for (key, _) in values(&snapshot)? {
            let field = string(&key)?;
            if self.reflected_property_owner(&class, &field)
                .is_some_and(|owner| owner.hook_contract.readonly.contains(&field))
            {
                return self.raise_error(format!("Cannot acquire reference to readonly property {class}::${field}"));
            }
            if let Some(value) = self.check_field_reference(frame, &class, object, &field)? {
                entries.push((key, value));
                continue;
            }
            let cell = self.heap.reference_property_at(object, &bytes(&field)?, None).map_err(|_| "foreach property reference")?;
            self.note_property_reference(object, &field, cell);
            entries.push((key, V::Reference(cell)));
        }
        Ok(generators::Cursor::Array(entries.into_iter()))
    }

    fn live_loop(
        &mut self,
        f: &mut Frame,
        name: &str,
        keyword: &T,
        dest: &Tokens,
        body: &Tokens,
    ) -> R<Flow> {
        loop {
            let next = &mut f.live.0.last_mut().ok_or("missing cursor")?.1;
            let pos = *next;
            *next += 1;
            let mut indirect;
            let slot = f.vars.get_mut(name).ok_or("missing iterable")?;
            let owner = if let V::Reference(id) = slot {
                Some(*id)
            } else {
                None
            };
            let current = if owner.is_none() {
                slot
            } else {
                indirect = self
                    .heap
                    .dereference(slot)
                    .map_err(|_| "iteration source")?
                    .share();
                &mut indirect
            };
            let V::Array(a) = current else {
                if matches!(current, V::Null | V::Undefined) {
                    if f.suppression == 0 && self.settings.displays(Settings::E_WARNING) {
                        diagnostics::render_at(
                            &mut self.output,
                            OUTPUT_LIMIT,
                            f.ctx.file.as_os_str().as_encoded_bytes(),
                            keyword.source_line().ok_or("foreach location")?,
                            b"\nWarning: ",
                            &[b"foreach() argument must be of type array|object, null given"],
                        )
                        .map_err(|_| "warning limit")?;
                    }
                    break;
                }
                return Err("expected iterable".into());
            };
            let Some((k, v)) = a.entry(pos) else { break };
            let id = self
                .heap
                .reference_for(v)
                .map_err(|_| "foreach reference")?;
            let key = match k.as_int() {
                Some(n) => V::Int(n),
                None => V::Bytes(
                    crate::ByteString::from_bytes(k.as_bytes().ok_or("key")?, OUTPUT_LIMIT)
                        .map_err(|_| "key limit")?,
                ),
            };
            if !matches!(v, V::Reference(_)) {
                a.set(k, V::Reference(id)).map_err(|_| "foreach slot")?;
                if let Some(cell) = owner {
                    self.heap
                        .assign_reference(cell, current)
                        .map_err(|_| "iteration write")?;
                }
            }
            self.bind_iteration(f, dest, (key, V::Reference(id)))?;
            match self.block(f, body)? {
                Flow::Break => break,
                v @ (Flow::Return(_) | Flow::Jump(_)) => return Ok(v),
                _ => {}
            }
        }
        Ok(Flow::Next)
    }
}

#[cfg(test)]
mod tests;
