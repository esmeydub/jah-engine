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

    pub(super) fn throwable_init(&mut self, object: ObjectId, class: &str, args: &[V]) -> R<()> {
        self.call_trace.note(object);
        let special = self.is_a(class, "ErrorException");
        for (index, key) in [
            (0, "message"),
            (1, "code"),
            (if special { 5 } else { 2 }, "previous"),
        ] {
            if let Some(value) = args.get(index) {
                if key == "previous"
                    && !matches!(value, V::Null)
                    && !matches!(value, V::Object(_) if self.object_class(value).is_ok_and(|actual| self.is_a(&actual, "Throwable")))
                {
                    continue;
                }
                self.heap
                    .set_property(object, &bytes(key)?, value)
                    .map_err(|_| "exception field")?;
            }
        }
        if special {
            let default = V::Int(i64::from(crate::ini::Settings::E_ERROR));
            let severity = args.get(2).unwrap_or(&default);
            self.heap
                .set_property(object, &bytes("severity")?, severity)
                .map_err(|_| "exception severity")?;
            if matches!(args.get(3), Some(V::Bytes(_))) {
                self.heap
                    .set_property(object, &bytes("file")?, &args[3])
                    .map_err(|_| "exception file")?;
                let zero = V::Int(0);
                self.heap
                    .set_property(object, &bytes("line")?, args.get(4).unwrap_or(&zero))
                    .map_err(|_| "exception line")?;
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
