//! PHP exceptions convert their message while rendering. Keep that call frame
//! visible if conversion itself raises an exception.
use super::*;

impl Request {
    fn throwable_message(&mut self, object: ObjectId, frame: &Frame) -> R<V> {
        let value = self
            .heap
            .property(object, b"message")
            .map_err(|_| "exception message")?
            .map_or(V::Null, V::share);
        let value = self.dynamic_return(value)?;
        self.cast_value(frame, "string", value)
    }

    pub(in crate::execution::units) fn native_throwable_message(
        &mut self,
        object: ObjectId,
        frame: &Frame,
    ) -> R<V> {
        let scope = self.throwable_native_scope(object, "getMessage")?;
        self.call_trace.enter(&scope, Some(object), Rc::from([]))?;
        let result = self.throwable_message(object, frame);
        self.call_trace.leave();
        result
    }

    fn throwable_native_scope(&self, object: ObjectId, method: &str) -> R<Context> {
        let class = self.object_class(&V::Object(object))?;
        let mut scope = Context::default();
        scope.class = if self.is_a(&class, "Exception") {
            "Exception".into()
        } else {
            "Error".into()
        };
        scope.function = method.into();
        scope.method = format!("{}::{method}", scope.class);
        Ok(scope)
    }

    fn render_native_throwable(&mut self, object: ObjectId, fatal: bool) -> R<String> {
        let scope = self.throwable_native_scope(object, "__toString")?;
        if !self.rendering_throwables.insert(object) {
            return self.raise_error("Recursive exception string conversion".into());
        }
        let result = self
            .call_trace
            .enter(&scope, Some(object), Rc::from([]))
            .and_then(|()| {
                let result = self.throwable_text(object, fatal);
                self.call_trace.leave();
                result
            });
        self.rendering_throwables.remove(&object);
        result
    }

    pub(in crate::execution::units) fn throwable_detail(
        &mut self,
        object: ObjectId,
        name: &str,
    ) -> Option<R<V>> {
        if name == "__toString" {
            return Some(
                self.render_native_throwable(object, false)
                    .and_then(|message| text(&message)),
            );
        }
        if !matches!(
            name,
            "getTrace"
                | "getTraceAsString"
                | "getLine"
                | "getFile"
                | "getCode"
                | "getPrevious"
                | "getSeverity"
                | "__toString"
        ) {
            return None;
        }
        Some((|| {
            let record = self.call_trace.raised.get(&object);
            let origin = record.and_then(|entry| entry.origin.as_ref());
            let frames = record.map_or(&[][..], |entry| entry.trace.as_slice());
            match name {
                "getTrace" => self.frames_array(
                    frames,
                    if self.settings.ignores_exception_arguments() {
                        2
                    } else {
                        0
                    },
                    usize::MAX,
                ),
                "getTraceAsString" => text(&self.stack_text(frames)),
                "getLine" => Ok(V::Int(self.throwable_location(object)?.map_or_else(
                    || origin.map_or(0, |site| self.call_trace.line(site) as i64),
                    |(_, line)| line,
                ))),
                "getFile" => text(&self.throwable_location(object)?.map_or_else(
                    || {
                        origin.map_or_else(String::new, |site| {
                            self.call_trace.file(site).to_string_lossy().into_owned()
                        })
                    },
                    |(file, _)| file,
                )),
                "getSeverity" => self
                    .heap
                    .property(object, b"severity")
                    .map_err(|_| "exception severity".into())
                    .and_then(|severity| {
                        severity
                            .map(V::share)
                            .ok_or_else(|| "exception has no severity".into())
                    }),
                "getCode" | "getPrevious" => {
                    let key = if name == "getCode" {
                        "code"
                    } else {
                        "previous"
                    };
                    Ok(self
                        .heap
                        .property(object, key.as_bytes())
                        .map_err(|_| "exception field")?
                        .map_or(
                            if name == "getCode" {
                                V::Int(0)
                            } else {
                                V::Null
                            },
                            V::share,
                        ))
                }
                _ => Err("exception method".into()),
            }
        })())
    }

    fn throwable_text(&mut self, object: ObjectId, fatal: bool) -> R<String> {
        let mut chain = vec![object];
        while let Some(&current) = chain.last() {
            let previous = self
                .heap
                .property(current, b"previous")
                .map_err(|_| "previous exception")?;
            let Some(V::Object(previous)) = previous else {
                break;
            };
            if chain.len() >= 128 || chain.contains(previous) {
                break;
            }
            chain.push(*previous);
        }
        let mut output = String::new();
        let prefix = if fatal {
            "\nFatal error: Uncaught "
        } else {
            ""
        };
        output.push_str(prefix);
        for id in chain.into_iter().rev() {
            let class = self.object_class(&V::Object(id))?;
            let message = string(&self.throwable_message(object, &Frame::default())?)?;
            let record = self.call_trace.raised.get(&id);
            let origin = record.and_then(|entry| entry.origin.as_ref());
            let frames = record.map_or(&[][..], |entry| entry.trace.as_slice());
            let (file, line) = self.throwable_location(id)?.unwrap_or_else(|| {
                (
                    origin.map_or_else(
                        || "[no active file]".into(),
                        |site| self.call_trace.file(site).to_string_lossy().into_owned(),
                    ),
                    origin.map_or(0, |site| self.call_trace.line(site) as i64),
                )
            });
            if output.len() != prefix.len() {
                output.push_str("\n\nNext ");
            }
            let detail = if message.is_empty() {
                String::new()
            } else {
                format!(": {message}")
            };
            let stack = self.stack_text(frames);
            output.push_str(&format!(
                "{class}{detail} in {file}:{line}\nStack trace:\n{stack}"
            ));
            if fatal && id == object {
                output.push_str(&format!("\n  thrown in {file} on line {line}\n"));
            }
            if output.len() > OUTPUT_LIMIT {
                return Err("exception trace output limit".into());
            }
        }
        Ok(output)
    }

    pub(super) fn finish_uncaught(&mut self) -> R<bool> {
        if !self.settings.uses_native_fatal() {
            return Ok(false);
        }
        let Some(V::Object(mut object)) = self.thrown.take() else {
            return Ok(false);
        };
        let site = self.call_trace.site.take();
        let result = (|| {
            for _ in 0..8 {
                let class = self.object_class(&V::Object(object))?;
                let rendered = if self.method(&class, "__toString").is_some() {
                    self.render_custom_throwable(object)
                } else {
                    self.render_native_throwable(object, true)
                };
                match rendered {
                    Ok(message) => {
                        if self.settings.displays(crate::ini::Settings::E_ERROR) {
                            crate::memory::reserve(&mut self.output, message.len(), OUTPUT_LIMIT)
                                .map_err(|_| "fatal output limit")?;
                            self.output.extend(message.as_bytes());
                        }
                        self.exit_status = Some(255);
                        return Ok(true);
                    }
                    Err(error) => {
                        if let Some(V::Object(replacement)) = self.thrown.take() {
                            object = replacement;
                        } else {
                            return Err(error);
                        }
                    }
                }
            }
            Err("exception rendering depth limit".into())
        })();
        self.call_trace.site = site;
        result
    }

    fn render_custom_throwable(&mut self, object: ObjectId) -> R<String> {
        let value = self.cast_value(&Frame::default(), "string", V::Object(object))?;
        let message = string(&value)?;
        let origin = self
            .call_trace
            .raised
            .get(&object)
            .and_then(|entry| entry.origin.as_ref());
        let (file, line) = self.throwable_location(object)?.unwrap_or_else(|| {
            origin.map_or_else(
                || ("[no active file]".into(), 0),
                |site| {
                    (
                        self.call_trace.file(site).to_string_lossy().into_owned(),
                        self.call_trace.line(site) as i64,
                    )
                },
            )
        });
        Ok(format!(
            "\nFatal error: Uncaught {message}\n  thrown in {file} on line {line}\n"
        ))
    }
}
