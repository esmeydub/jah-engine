//! Native throwable construction and explicit source information.
use super::*;

impl Request {
    pub(super) fn throw_expression<T>(&mut self, frame: &mut Frame, expression: &Tokens) -> R<T> {
        let value = self.eval(frame, expression)?;
        if !matches!(&value, V::Object(_)) {
            return self.raise_error("Can only throw objects".into());
        }
        let name = self.object_class(&value)?;
        if !self.is_a(&name, "Throwable") {
            return self.raise_error("Cannot throw objects that do not implement Throwable".into());
        }
        self.thrown = Some(value);
        Err(format!("uncaught {name}"))
    }

    pub(super) fn throwable_init(
        &mut self, object: ObjectId, class: &str, arguments: call_arguments::Arguments,
    ) -> R<()> {
        let native = if self.is_a(class, "ErrorException") {
            "ErrorException"
        } else if self.is_a(class, "Exception") {
            "Exception"
        } else {
            "Error"
        };
        let mut scope = Context::default();
        scope.class = native.into();
        scope.function = "__construct".into();
        scope.method = format!("{native}::__construct");
        let args: Rc<[V]> = arguments.values.into();
        self.call_trace.enter_named(&scope, Some(object), args.clone(),
            arguments.named.iter().map(|(key, value)| (key.clone(), value.share())).collect())?;
        let result = self.apply_throwable_constructor(object, class, &scope, &args, arguments.named);
        self.call_trace.leave();
        result
    }

    fn apply_throwable_constructor(
        &mut self, object: ObjectId, class: &str, scope: &Context,
        positional: &[V], named: Vec<(String, V)>,
    ) -> R<()> {
        let ordinary = [("message", "string"), ("code", "int"), ("previous", "Throwable|null")];
        let extended = [("message", "string"), ("code", "int"), ("severity", "int"),
            ("filename", "string|null"), ("line", "int|null"), ("previous", "Throwable|null")];
        let special = scope.class == "ErrorException";
        let parameters: &[(&str, &str)] = if special { &extended } else { &ordinary };
        if positional.len() > parameters.len() {
            return self.native_exception("ArgumentCountError", format!("{}() expects at most {} arguments, {} given",
                scope.method, parameters.len(), positional.len()));
        }
        let mut values = [None, None, None, None, None, None];
        for (target, value) in values.iter_mut().zip(positional) {
            *target = Some(value.share());
        }
        for (name, value) in named {
            let Some(index) = parameters.iter().position(|(parameter, _)| *parameter == name) else {
                return self.raise_error(format!("Unknown named parameter ${name}"));
            };
            if values[index].replace(value).is_some() {
                return self.raise_error(format!("Named parameter ${name} overwrites previous argument"));
            }
        }
        let frame = Frame { ctx: scope.clone(), ..Frame::default() };
        let strict = self.call_trace.site_strict();
        for (index, ((parameter, expected), value)) in parameters.iter().zip(values.iter_mut()).enumerate() {
            let Some(original) = value.take() else { continue };
            let dereferenced = self.dynamic_return(original)?;
            let groups = expected.split('|').map(|atom| vec![atom.to_owned()]).collect();
            let contract = call_types::Contract { groups };
            let converted = self.coerce_call_value(scope, &contract, &dereferenced, strict)?;
            let Some(converted) = converted else {
                let expected = expected.replace("|null", "");
                let expected = if matches!(*parameter, "filename" | "line" | "previous") {
                    format!("?{expected}")
                } else {
                    expected
                };
                let actual = self.call_diagnostic_type(&dereferenced)?;
                return self.native_exception("TypeError", format!(
                    "{}(): Argument #{} (${parameter}) must be of type {expected}, {actual} given",
                    scope.method, index + 1,
                ));
            };
            *value = Some(converted);
        }
        if special && values[2].is_none() {
            values[2] = Some(V::Int(i64::from(crate::ini::Settings::E_ERROR)));
        }
        for ((parameter, _), value) in parameters.iter().zip(values) {
            let Some(value) = value.filter(|value| !matches!(value, V::Null)) else { continue };
            let field = if *parameter == "filename" { "file" } else { parameter };
            if self.hooked_property_owner(class, field).is_some() {
                self.write_field(&frame, object, field, value)?;
            } else if let Some(cell) = self.property_reference_id(object, field) {
                self.assign_tracked_reference(cell, &value)?;
            } else {
                self.heap.set_property(object, &bytes(field)?, &value).map_err(|_| "exception field")?;
            }
        }
        Ok(())
    }

    pub(super) fn chain_throwable(&mut self,next:&V,previous:&V) -> R<()> {
        let (V::Object(mut next),V::Object(previous)) = (next,previous) else { return Ok(()); };
        let mut seen = HashSet::new();
        for _ in 0..128 {
            if next == *previous || !seen.insert(next) { return Ok(()); }
            let value = self.heap.property(next,b"previous").map_err(|_|"previous exception")?;
            if let Some(V::Object(next_value)) = value {
                next = *next_value;
            } else {
                self.heap.set_property(next,&bytes("previous")?,&V::Object(*previous)).map_err(|_|"previous exception")?;
                return Ok(());
            }
        }
        Err("exception chain limit".into())
    }

    pub(super) fn throwable_location(&self, object: ObjectId) -> R<Option<(String, i64)>> {
        let file = self
            .heap
            .property(object, b"file")
            .map_err(|_| "exception file")?;
        let line = self
            .heap
            .property(object, b"line")
            .map_err(|_| "exception line")?;
        if let (Some(V::Bytes(_)), Some(V::Int(line))) = (file, line) {
            return Ok(Some((string(file.ok_or("exception file")?)?, *line)));
        }
        Ok(None)
    }
}
