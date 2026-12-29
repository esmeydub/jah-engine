//! Source locations, stack inspection and uncaught Throwable rendering.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Site {
    source: usize,
    offset: u32,
    explicit_line: Option<u32>,
    suppression: usize,
}

pub(super) struct Call {
    caller: Option<Site>,
    context: Context,
    receiver: Option<V>,
    arguments: Rc<[V]>,
    named: Option<Rc<[(String, V)]>>,
}

impl Call {
    fn is_instance_call(&self) -> bool {
        self.receiver.is_some() || self.context.function.eq_ignore_ascii_case("__construct")
            && !self.context.static_function
    }
}

impl Clone for Call {
    fn clone(&self) -> Self {
        Self {
            caller: self.caller,
            context: self.context.clone(),
            receiver: self.receiver.as_ref().map(V::share),
            arguments: self.arguments.clone(),
            named: self.named.clone(),
        }
    }
}

pub(super) struct Raised {
    origin: Option<Site>,
    trace: Vec<Call>,
}

struct Source {
    file: Rc<PathBuf>,
    lines: Vec<u32>,
    strict: bool,
    comments: crate::compiler::units::DocComments,
    block_ends: Rc<[(u32, u32)]>,
    anonymous_classes: Rc<[u32]>,
    first_anonymous: usize,
    halt_offset: Option<u32>,
}

#[derive(Default)]
pub(super) struct CallTrace {
    pub(super) site: Option<Site>,
    sources: Vec<Source>,
    next_anonymous: usize,
    calls: Vec<Call>,
    pub(super) raised: Map<ObjectId, Raised>,
}

impl CallTrace {
    pub(super) fn source(&mut self, file: Rc<PathBuf>, bytes: &[u8]) -> usize {
        let mut lines = vec![0];
        for (offset, byte) in bytes.iter().enumerate() {
            if *byte == b'\n' || (*byte == b'\r' && bytes.get(offset + 1) != Some(&b'\n')) {
                lines.push(offset as u32 + 1);
            }
        }
        let source = self.sources.len();
        self.sources.push(Source {
            file,
            lines,
            strict: false,
            comments: Default::default(),
            block_ends: Default::default(),
            anonymous_classes: Default::default(),
            first_anonymous: 0,
            halt_offset: None,
        });
        source
    }

    pub(super) fn register_declarations(&mut self, source: usize, unit: &crate::compiler::units::Prepared) {
        self.sources[source].comments = unit.comments.clone();
        let origin = &mut self.sources[source];
        origin.block_ends = unit.block_ends.clone();
        origin.anonymous_classes = unit.anonymous_classes.clone();
        origin.first_anonymous = self.next_anonymous;
        origin.halt_offset = unit.halt_offset;
        self.next_anonymous += origin.anonymous_classes.len();
    }

    pub(super) fn anonymous_index(&self, context: &Context, position: u32) -> Option<usize> {
        let origin = self.sources.get(context.source?)?;
        let index = origin.anonymous_classes.binary_search(&position).ok()?;
        Some(origin.first_anonymous + index)
    }

    pub(super) fn line_at(&self, context: &Context, position: u32) -> Option<u32> {
        let origin = self.sources.get(context.source?)?;
        Some(origin.lines.partition_point(|&offset| offset <= position) as u32)
    }

    pub(super) fn block_end(&self, context: &Context, position: u32) -> Option<u32> {
        let origin = self.sources.get(context.source?)?;
        let index = origin.block_ends.binary_search_by_key(&position, |&(open, _)| open).ok()?;
        let end = origin.block_ends[index].1;
        Some(origin.lines.partition_point(|&offset| offset <= end) as u32)
    }

    pub(super) fn doc_comment(&self, context: &Context, position: u32) -> Option<Rc<[u8]>> {
        let comments = &self.sources.get(context.source?)?.comments;
        let index = comments.binary_search_by_key(&position, |(offset, _)| *offset).ok()?;
        Some(comments[index].1.clone())
    }

    pub(super) fn eval_location(&mut self, source: usize, offset: u32) -> Option<Site> {
        self.site.replace(Site { source, offset, explicit_line: None, suppression: 0 })
    }

    pub(super) fn location(&mut self, frame: &Frame, token: &T) -> Option<Site> {
        let previous = self.site.take();
        self.site = frame.ctx.source.map(|source| Site {
            source,
            offset: token.pos,
            explicit_line: token.source_line(),
            suppression: frame.suppression,
        });
        previous
    }

    pub(super) fn current_line(&self) -> u32 {
        self.site.as_ref().map_or(1, |site| self.line(site) as u32)
    }

    fn line(&self, site: &Site) -> usize {
        if let Some(line) = site.explicit_line {
            return line as usize;
        }
        self.sources[site.source]
            .lines
            .partition_point(|offset| *offset <= site.offset)
    }

    fn file(&self, site: &Site) -> &Path {
        &self.sources[site.source].file
    }

    pub(super) fn set_strict(&mut self, context: &Context, strict: bool) {
        if let Some(source) = context.source {
            self.sources[source].strict = strict;
        }
    }

    pub(super) fn caller_strict(&self) -> bool {
        self.calls
            .last()
            .and_then(|call| call.caller)
            .is_some_and(|site| self.sources[site.source].strict)
    }

    pub(super) fn caller_label(&self) -> Option<(String, usize)> {
        let site = self.calls.last()?.caller.as_ref()?;
        Some((
            self.file(site).to_string_lossy().into_owned(),
            self.line(site),
        ))
    }

    pub(super) fn diagnostic_origin(&self) -> (Frame,u32) {
        let mut frame = Frame::default();
        let Some(site) = &self.site else {
            frame.ctx.file = Rc::new(PathBuf::from("Unknown"));
            return (frame,0);
        };
        frame.ctx.file = self.sources[site.source].file.clone();
        frame.ctx.source = Some(site.source);
        frame.suppression = site.suppression;
        (frame,self.line(site) as u32)
    }

    pub(super) fn site_strict(&self) -> bool {
        self.site.is_some_and(|site| self.sources[site.source].strict)
    }

    pub(super) fn scope_strict(&self, context: &Context) -> bool {
        context
            .source
            .is_some_and(|source| self.sources[source].strict)
    }

    pub(super) fn callable_label(&self, context: &Context) -> String {
        if let Some(prefix) = context.function.strip_suffix("{closure}") {
            let line = context.declaration_line.unwrap_or(1);
            format!("{prefix}{{closure:{}:{line}}}", context.file.display())
        } else if let Some(class) = anonymous_classes::display(&context.class) {
            context.method.strip_prefix(&context.class)
                .map_or_else(|| context.method.clone(), |method| format!("{class}{method}"))
        } else {
            context.method.clone()
        }
    }

    pub(super) fn callable_display_name(&self, context: &Context) -> String {
        if context.function.ends_with("{closure}") {
            self.callable_label(context)
        } else if context.method.is_empty() {
            context.function.clone()
        } else {
            context.method.clone()
        }
    }

    pub(super) fn definition(&mut self, scope: &Context) -> Option<Site> {
        let previous = self.site;
        self.site = scope.source.map(|source| Site {
            source, offset: 0, explicit_line: scope.declaration_line, suppression: 0,
        });
        previous
    }

    pub(super) fn at_declaration(&mut self, scope: &Context, line: Option<u32>) -> Option<Site> {
        let previous = self.site;
        if let (Some(source), Some(line)) = (scope.source, line) {
            self.site = Some(Site { source, offset: 0, explicit_line: Some(line),
                suppression: previous.map_or(0, |site| site.suppression) });
        }
        previous
    }

    pub(super) fn enter(
        &mut self,
        context: &Context,
        receiver: Option<ObjectId>,
        arguments: Rc<[V]>,
    ) -> R<()> {
        self.enter_named(context, receiver, arguments, Vec::new())
    }
    pub(super) fn enter_named(
        &mut self,
        context: &Context,
        receiver: Option<ObjectId>,
        arguments: Rc<[V]>,
        named: Vec<(String, V)>,
    ) -> R<()> {
        if self.calls.len() >= 192 {
            return Err("unit trace depth".into());
        }
        self.calls.push(Call {
            caller: self.site,
            context: context.clone(),
            receiver: receiver.map(V::Object),
            arguments,
            named: (!named.is_empty()).then(|| named.into()),
        });
        Ok(())
    }

    pub(super) fn current_args(&self) -> Option<Rc<[V]>> {
        self.calls.last().map(|call|call.arguments.clone())
    }

    pub(super) fn leave(&mut self) {
        self.calls.pop();
    }

    pub(super) fn note(&mut self, object: ObjectId) {
        self.raised.entry(object).or_insert_with(|| Raised {
            origin: self.site,
            trace: self.calls.clone(),
        });
    }

    pub(super) fn roots<'a>(
        &'a self,
        live: &mut Vec<&'a V>,
        owned: &mut Vec<(ObjectId, ObjectId, &'a V)>,
    ) {
        for call in &self.calls {
            live.extend(call.receiver.iter());
            live.extend(call.arguments.iter());
            live.extend(call.named.as_deref().unwrap_or_default().iter().map(|(_, value)| value));
        }
        for (&object, raised) in &self.raised {
            for call in &raised.trace {
                owned.extend(
                    call.receiver
                        .iter()
                        .chain(call.arguments.iter())
                        .chain(call.named.as_deref().unwrap_or_default().iter().map(|(_, value)| value))
                        .map(|value| (object, object, value)),
                );
            }
        }
    }
}

impl Request {
    fn trace_set(array: &mut PhpArray, key: &str, value: V) -> R<()> {
        array
            .set(Key::bytes(key.as_bytes()), value)
            .map_err(|_| "trace key")?;
        Ok(())
    }

    pub(super) fn debug_frames(&self, flags: i64, limit: usize) -> R<V> {
        self.frames_array(&self.call_trace.calls, flags, limit)
    }

    fn frames_array(&self, frames: &[Call], flags: i64, limit: usize) -> R<V> {
        let mut output = self.array();
        for frame in frames.iter().rev().take(limit) {
            let mut entry = self.array();
            if let Some(site) = &frame.caller {
                Self::trace_set(
                    &mut entry,
                    "file",
                    text(&self.call_trace.file(site).to_string_lossy())?,
                )?;
                Self::trace_set(
                    &mut entry,
                    "line",
                    V::Int(self.call_trace.line(site) as i64),
                )?;
            }
            Self::trace_set(
                &mut entry,
                "function",
                text(&self.call_label(frame, false))?,
            )?;
            if !frame.context.class.is_empty() && !frame.context.function.ends_with("{closure}") {
                Self::trace_set(&mut entry, "class", text(&frame.context.class)?)?;
                if flags & 1 != 0 {
                    if let Some(object) = &frame.receiver {
                        Self::trace_set(&mut entry, "object", object.share())?;
                    }
                }
                Self::trace_set(
                    &mut entry,
                    "type",
                    text(if frame.is_instance_call() { "->" } else { "::" })?,
                )?;
            }
            if flags & 2 == 0 {
                let mut args = self.array();
                for value in frame.arguments.iter() {
                    let value = self.heap.dereference(value).map_err(|_| "trace argument")?;
                    args.append(value.share())
                        .map_err(|_| "trace argument count")?;
                }
                for (name, value) in frame.named.as_deref().unwrap_or_default().iter() {
                    let value = self.heap.dereference(value).map_err(|_| "trace argument")?;
                    Self::trace_set(&mut args, name, value.share())?;
                }
                Self::trace_set(&mut entry, "args", V::Array(args))?;
            }
            output
                .append(V::Array(entry))
                .map_err(|_| "trace frame count")?;
        }
        Ok(V::Array(output))
    }

    fn call_label(&self, frame: &Call, qualified: bool) -> String {
        if frame.context.function.ends_with("{closure}") {
            let context = &frame.context;
            let line = context.declaration_line.unwrap_or(1);
            let prefix = context.function.strip_suffix("{closure}").unwrap_or("");
            return format!("{prefix}{{closure:{}:{line}}}", context.file.display());
        }
        if !qualified || frame.context.class.is_empty() {
            return frame.context.function.clone();
        }
        format!(
            "{}{}{}",
            frame.context.class,
            if frame.is_instance_call() { "->" } else { "::" },
            frame.context.function
        )
    }

    fn compact_argument(&self, value: &V) -> String {
        let Ok(value) = self.heap.dereference(value) else {
            return "NULL".into();
        };
        match value {
            V::Null | V::Undefined => "NULL".into(),
            V::Bool(true) => "true".into(),
            V::Bool(false) => "false".into(),
            V::Int(value) => value.to_string(),
            V::Float(value) => value.to_string(),
            V::Array(_) => "Array".into(),
            V::Object(id) => format!(
                "Object({})",
                self.objects
                    .get(id)
                    .map_or("object", String::as_str)
                    .split('\0')
                    .next()
                    .unwrap_or("object")
            ),
            V::Bytes(value) => {
                let bytes = value.as_bytes();
                let mut rendered = String::from("'");
                for byte in bytes.iter().take(15) {
                    match byte {
                        b'\n' => rendered.push_str("\\n"),
                        b'\r' => rendered.push_str("\\r"),
                        b'\t' => rendered.push_str("\\t"),
                        b'\\' => rendered.push_str("\\\\"),
                        b'\'' => rendered.push_str("\\'"),
                        b' '..=b'~' => rendered.push(char::from(*byte)),
                        _ => rendered.push_str(&format!("\\x{byte:02X}")),
                    }
                }
                if bytes.len() > 15 {
                    rendered.push_str("...");
                }
                rendered.push(char::from(39));
                rendered
            }
            V::Reference(_) => "NULL".into(),
        }
    }

    fn trace_text(&self, frames: &[Call], args: bool, limit: usize) -> String {
        let mut output = String::new();
        for (index, call) in frames.iter().rev().take(limit).enumerate() {
            if let Some(caller) = &call.caller {
                output.push_str(&format!(
                    "#{index} {}({}): ",
                    self.call_trace.file(caller).display(),
                    self.call_trace.line(caller)
                ));
            } else {
                output.push_str(&format!("#{index} [internal function]: "));
            }
            output.push_str(&self.call_label(call, true));
            output.push('(');
            if args {
                for (i, value) in call.arguments.iter().enumerate() {
                    if i != 0 {
                        output.push_str(", ");
                    }
                    output.push_str(&self.compact_argument(value));
                    if output.len() > 32768 {
                        break;
                    }
                }
            }
            if args && output.len() < 32768 {
                for (i, (name, value)) in call.named.as_deref().unwrap_or_default().iter().enumerate() {
                    if i != 0 || !call.arguments.is_empty() {
                        output.push_str(", ");
                    }
                    output.push_str(name);
                    output.push_str(": ");
                    output.push_str(&self.compact_argument(value));
                    if output.len() > 32768 {
                        break;
                    }
                }
            }
            output.push_str(")\n");
        }
        output
    }

    fn stack_text(&self, frames: &[Call]) -> String {
        let mut output = self.trace_text(
            frames,
            !self.settings.ignores_exception_arguments(),
            usize::MAX,
        );
        output.push_str(&format!("#{} {{main}}", frames.len()));
        output
    }

    pub(super) fn trace_limit(&self, limit: i64) -> usize {
        if limit < 0 {
            self.call_trace
                .calls
                .len()
                .saturating_sub(limit.unsigned_abs().try_into().unwrap_or(usize::MAX))
        } else if limit == 0 {
            usize::MAX
        } else {
            limit.try_into().unwrap_or(usize::MAX)
        }
    }

    pub(super) fn print_trace(&mut self, flags: i64, limit: usize) -> R<V> {
        let output = self.trace_text(&self.call_trace.calls, flags & 2 == 0, limit);
        crate::memory::reserve(&mut self.output, output.len(), OUTPUT_LIMIT)
            .map_err(|_| "trace output limit")?;
        self.output.extend(output.as_bytes());
        Ok(V::Null)
    }

    pub(super) fn throwable_detail(&self, object: ObjectId, name: &str) -> Option<R<V>> {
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
                "__toString" => text(&self.throwable_text(object, false)?),
                _ => Err("exception method".into()),
            }
        })())
    }

    fn throwable_text(&self, object: ObjectId, fatal: bool) -> R<String> {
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
            let message = self
                .heap
                .property(id, b"message")
                .map_err(|_| "exception message")?
                .map(string)
                .transpose()?
                .unwrap_or_default();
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

    pub(super) fn complete_phase<T>(&mut self, result: R<T>) -> R<()> {
        let Err(error) = result else {
            return Ok(());
        };
        if self.exit_status.is_some() {
            return Ok(());
        }
        let handler = self
            .handlers
            .get("exception_handler")
            .and_then(|stack| stack.last())
            .filter(|callback| !matches!(callback, V::Null))
            .map(V::share);
        if let (Some(handler), Some(exception)) = (handler, self.thrown.as_ref()) {
            let value = exception.share();
            self.thrown = None;
            if self.invoke(&handler, vec![value]).is_ok() {
                return Ok(());
            }
        }
        if self.finish_uncaught()? {
            Ok(())
        } else {
            Err(error)
        }
    }

    fn finish_uncaught(&mut self) -> R<bool> {
        if !self.settings.uses_native_fatal() {
            return Ok(false);
        }
        let Some(V::Object(object)) = self.thrown.take() else {
            return Ok(false);
        };
        if self.settings.displays(crate::ini::Settings::E_ERROR) {
            let message = self.throwable_text(object, true)?;
            crate::memory::reserve(&mut self.output, message.len(), OUTPUT_LIMIT)
                .map_err(|_| "fatal output limit")?;
            self.output.extend(message.as_bytes());
        }
        self.exit_status = Some(255);
        Ok(true)
    }
}


impl Request {
    pub(super) fn halt_constant(&mut self, frame: &Frame) -> R<V> {
        let offset = frame.ctx.source
            .and_then(|source| self.call_trace.sources.get(source))
            .and_then(|source| source.halt_offset);
        match offset {
            Some(offset) => Ok(V::Int(i64::from(offset))),
            None => self.raise_error("Undefined constant \"__COMPILER_HALT_OFFSET__\"".into()),
        }
    }
}
