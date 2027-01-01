//! Closure dump fields are views of actual callable metadata and captured data.
use super::*;

impl Request {
    pub(super) fn debug_native_values(
        &mut self,
        value: &V,
        debug: Option<&PhpArray>,
    ) -> R<Map<ObjectId, PhpArray>> {
        let mut views = Map::new();
        if self.closures.is_empty() && self.named_callbacks.is_empty()
            && self.weak_refs.is_empty() && self.generators.is_empty() && self.iterators.is_empty() && self.trampolines.is_empty()
        {
            return Ok(views);
        }
        let mut stack = vec![value.share()];
        if let Some(fields) = debug {
            stack.push(V::Array(fields.share()));
        }
        let mut objects = HashSet::new();
        while let Some(value) = stack.pop() {
            self.work = self.work.checked_sub(1).ok_or("closure debug work limit")?;
            match self
                .heap
                .dereference(&value)
                .map_err(|_| "closure debug reference")?
            {
                V::Array(array)
                    if array.has_identity_edges() =>
                {
                    push_array_values(&mut stack, array, self.work)?;
                }
                V::Object(id) if objects.insert(*id) => {
                    let id = *id;
                    if let Some(fields) = self.native_debug_fields(id)? {
                        push_array_values(&mut stack, &fields, self.work)?;
                        views.insert(id, fields);
                    } else {
                        let (_, fields) = self
                            .heap
                            .comparison_fields(id)
                            .map_err(|_| "closure debug object")?;
                        if fields.len() > self.work.saturating_sub(stack.len()) {
                            return Err("closure debug work limit".into());
                        }
                        stack.extend(fields.iter().map(|(_, value)| value.share()));
                    }
                }
                _ => {}
            }
        }
        Ok(views)
    }

    fn native_debug_fields(&mut self, id: ObjectId) -> R<Option<PhpArray>> {
        if let Some(function) = self.closures.get(&id).cloned() {
            return self.closure_fields(&function).map(Some);
        }
        let mut fields = self.array();
        if let Some((_, name)) = self.named_callbacks.get(&id) {
            field(&mut fields, "function", text(name)?)?;
            let mut parameters = self.array();
            for slot in super::reflection_native::parameter_specs(name) {
                field(&mut parameters, &format!("${}", slot.name), text(if slot.optional { "<optional>" } else { "<required>" })?)?;
            }
            if !parameters.is_empty() {
                field(&mut fields, "parameter", V::Array(parameters))?;
            }
        } else if let Some(trampoline) = self.trampolines.get(&id) {
            field(&mut fields, "function", text(&format!("{}::{}", trampoline.class, trampoline.method))?)?;
            if matches!(trampoline.target, V::Object(_)) {
                field(&mut fields, "this", trampoline.target.share())?;
            }
        } else if let Some(target) = self.weak_refs.get(&id).copied() {
            let value = if self.heap.is_live(target) { V::Object(target) } else { V::Null };
            field(&mut fields, "object", value)?;
        } else if let Some(generator) = self.generators.get(&id) {
            let name = reflection_function_name(&generator.frame.ctx);
            field(&mut fields, "function", text(&name)?)?;
        } else if let Some((items, _)) = self.iterators.get(&id)
            .filter(|_| self.objects.get(&id).is_some_and(|name| name.eq_ignore_ascii_case("ArrayIterator")))
        {
            self.work = self.work.checked_sub(items.len()).ok_or("iterator debug work limit")?;
            let mut storage = self.array();
            for (key_value, value) in items {
                storage.set(key(key_value)?, value.share()).map_err(|_| "iterator debug storage")?;
            }
            field(&mut fields, "\0ArrayIterator\0storage", V::Array(storage))?;
        } else {
            return Ok(None);
        }
        Ok(Some(fields))
    }

    fn closure_fields(&mut self, function: &Function) -> R<PhpArray> {
        let context = &function.ctx;
        let mut fields = self.array();
        if context.function_closure || context.method_closure {
            field(&mut fields, "function", text(&context.method)?)?;
        } else {
            let line = context.declaration_line.unwrap_or(1);
            let path = context.file.to_string_lossy();
            field(&mut fields, "name", text(&closure_name(context))?)?;
            field(&mut fields, "file", text(&path)?)?;
            field(&mut fields, "line", V::Int(i64::from(line)))?;
        }
        let mut statics = self.array();
        for name in &context.capture_order {
            if let (Some(name_key), Some(value)) =
                (name.strip_prefix('$'), function.captures.get(name))
            {
                field(&mut statics, name_key, value.share())?;
            }
        }
        self.closure_static_fields(&function.body.code, &context.file, &mut statics)?;
        if !statics.is_empty() {
            field(&mut fields, "static", V::Array(statics))?;
        }
        if let Some(receiver) = function.captures.get("$this") {
            field(&mut fields, "this", receiver.share())?;
        }
        let mut parameters = self.array();
        let slots = function.params.slots();
        let required = slots
            .iter()
            .rposition(|slot| slot.default.is_none() && !slot.variadic);
        for (index, slot) in slots.iter().enumerate() {
            let Some(name) = slot.name else { continue };
            let mut name = function.params[name].s().to_owned();
            if slot.by_reference {
                name.insert(0, '&');
            }
            let label = if required.is_some_and(|last| index <= last) {
                "<required>"
            } else {
                "<optional>"
            };
            field(&mut parameters, &name, text(label)?)?;
        }
        if !parameters.is_empty() {
            field(&mut fields, "parameter", V::Array(parameters))?;
        }
        Ok(fields)
    }

    fn closure_static_fields(
        &mut self,
        body: &Tokens,
        file: &Rc<PathBuf>,
        output: &mut PhpArray,
    ) -> R<()> {
        let mut index = 0;
        while index < body.len() {
            self.work = self.work.checked_sub(1).ok_or("closure debug work limit")?;
            let tail = &body[index..];
            if s(tail, 0) == "static" && s(tail, 1).starts_with('$') {
                let end = seek(tail, ";")?;
                for item in parts(&tail[1..end]) {
                    let Some(name) = s(item, 0).strip_prefix('$') else {
                        continue;
                    };
                    let site = (file.clone(), tail[0].pos as usize);
                    let value = self.locals.get(&site).map_or_else(
                        || constant_initializer(&item[1..]),
                        |value| Ok(value.share()),
                    )?;
                    field(output, name, value)?;
                }
                index += end + 1;
                continue;
            }
            if matches!(
                s(tail, 0),
                "function" | "class" | "trait" | "interface" | "enum"
            ) {
                if let Ok(end) = seek(tail, "{") {
                    index += end + 1;
                    continue;
                }
            }
            if s(tail, 0) == "{" {
                self.closure_static_fields(tail[0].body(), file, output)?;
            }
            index += 1;
        }
        Ok(())
    }
}

fn constant_initializer(tokens: &Tokens) -> R<V> {
    let [assign, value] = tokens else {
        return Ok(V::Null);
    };
    if assign.s() != "=" {
        return Ok(V::Null);
    }
    if let Ok(num) = value.s().parse::<i64>() {
        return Ok(V::Int(num));
    }
    if let Ok(num) = value.s().parse::<f64>() {
        return Ok(V::Float(num));
    }
    if let Some(literal) = value.s().strip_prefix('\'') {
        return text(&decode(literal, false)?);
    }
    if let Some(literal) = value.s().strip_prefix('"') {
        if !literal.contains('$') {
            return text(&decode(literal, true)?);
        }
    }
    match value.s().to_ascii_lowercase().as_str() {
        "true" => Ok(V::Bool(true)),
        "false" => Ok(V::Bool(false)),
        _ => Ok(V::Null),
    }
}

fn field(fields: &mut PhpArray, name: &str, value: V) -> R<()> {
    fields
        .set(Key::bytes(name.as_bytes()), value)
        .map_err(|_| "closure debug field")?;
    Ok(())
}

fn push_array_values(stack: &mut Vec<V>, array: &PhpArray, work: usize) -> R<()> {
    if array.len() > work.saturating_sub(stack.len()) {
        return Err("closure debug work limit".into());
    }
    stack.extend(
        (0..array.len()).filter_map(|index| array.entry(index).map(|(_, value)| value.share())),
    );
    Ok(())
}


pub(super) fn closure_name(context: &Context) -> String {
    let line = context.declaration_line.unwrap_or(1);
    if context.closure_container.starts_with("{closure:") {
        format!("{{closure:{}:{line}}}", context.closure_container)
    } else if !context.closure_container.is_empty() {
        format!("{{closure:{}():{line}}}", context.closure_container)
    } else {
        let prefix = if context.ns.is_empty() {
            String::new()
        } else {
            format!("{}\\", context.ns)
        };
        format!("{prefix}{{closure:{}:{line}}}", context.file.display())
    }
}

pub(super) fn lexical_owner(context: &Context) -> String {
    if context.function.ends_with("{closure}") {
        closure_name(context)
    } else {
        context.method.clone()
    }
}

pub(super) fn reflection_function_name(context: &Context) -> String {
    if context.function.ends_with("{closure}") {
        closure_name(context)
    } else {
        context.function.clone()
    }
}
