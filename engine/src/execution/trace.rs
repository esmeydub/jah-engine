//! Source positions and bounded, byte-preserving PHP exception diagnostics.
use super::{append_integer, append_output, float_text::FloatText, integer_bytes, Error, SavedFrame, ThrowableClass};
use crate::{ByteString, Heap, ObjectId, PackedValues, Value};

const TRACE_LIMIT: usize = 1_048_576;
pub(super) const TRACE_WORK: usize = 64 * 1_048_576;
const STRING_PARAM_LIMIT: usize = 15;
const STACK_HEADING: &[u8] = b"\nStack trace:\n";
const MAIN_STACK: &[u8] = b"\nStack trace:\n#0 {main}";
const MAIN_FRAME: &[u8] = MAIN_STACK.split_at(STACK_HEADING.len()).1;

#[derive(Debug)]
pub(crate) struct Site {
    pub pc: usize,
    pub line: u32,
    pub supplied: usize,
    pub called_class:Option<u8>,
    pub direct:bool,
    pub quiet_undefined_receiver: bool,
}

/// Compiler-owned lexical identity for closures and their diagnostics.
#[derive(Debug)]
pub(crate) struct ClosureIdentity {
    pub(crate) source_offset: usize,
    pub(crate) root: Option<ByteString>,
    pub(crate) lines: Vec<u32>,
    pub(crate) lexical_class: Option<usize>,
    pub(crate) bound_this: bool,
    pub(crate) is_static: bool,
    pub(crate) receiver:Option<usize>,
    pub(crate) uses_this:bool,
}

#[derive(Debug)]
pub(crate) struct Body {
    pub(crate) declaration_line:u32,
    pub(crate) closure_identity: Option<ClosureIdentity>,
    pub name: ByteString,
    pub class: Option<usize>,
    pub is_static: bool,
    pub sites: Vec<Site>,
    pub params: usize,
    /// Names of formal parameters by register index; slot zero is the receiver for instance methods.
    /// Present with or without PHP diagnostic formatting.
    pub(crate) parameter_names: Vec<ByteString>,
    /// Trailing defaults of the fixed parameters (the variadic register, if any,
    /// is excluded). The receiver is never a defaulted formal.
    pub(crate) parameter_defaults: Vec<Value>,
    pub variables: Vec<(usize, ByteString)>,
    pub variadic: bool,
    pub(crate) return_type: Option<super::return_types::ReturnType>,
}

#[derive(Debug)]
pub(crate) struct Layout {
    pub internal_class:bool,
    pub strict_types:bool,
    pub generators:Vec<(usize, ByteString)>,
    pub anonymous:Vec<(usize,u32)>,
    pub enum_mask:u64,
    pub hook_names:Vec<(&'static [u8],ByteString)>,
    pub main: Vec<Site>,
    pub bodies: Vec<Body>,
    pub classes: Vec<ByteString>,
    pub variables: Vec<(usize, ByteString)>,
    pub(crate) authority: super::class_authority::Authority,
}

#[derive(Clone, Copy)]
pub(crate) struct Source<'a> {
    pub layout: &'a Layout,
    pub file: &'a [u8],
    pub php_fatal: bool,
    pub settings: Option<crate::ini::Settings>,
}

#[derive(Debug)]
pub(crate) struct Trace {
    pub severity:i64,
    pub filename:Option<ByteString>,
    pub line: u32,
    pub frames: Vec<u8>,
    pub(crate) argument_type_failure: bool,
}

pub(super) fn site(layout: &Layout, body: Option<usize>, pc: usize) -> Option<&Site> {
    let entries = match body {
        Some(i) => &layout.bodies.get(i)?.sites,
        None => &layout.main,
    };
    entries.binary_search_by_key(&pc, |entry| entry.pc).ok().map(|index| &entries[index])
}

pub(super) fn variable(layout: &Layout, body: Option<usize>, slot: usize) -> Option<&[u8]> {
    let names = match body {
        Some(index) => &layout.bodies.get(index)?.variables,
        None => &layout.variables,
    };
    let index = names.binary_search_by_key(&slot, |entry| entry.0).ok()?;
    Some(names[index].1.as_bytes())
}

struct Text {
    bytes: Vec<u8>,
    limit: usize,
}
impl Text {
    fn new(limit: usize) -> Self { Self { bytes: Vec::new(), limit } }
    fn bytes(&mut self, bytes: &[u8]) -> Result<(), Error> { append_output(&mut self.bytes, bytes, self.limit) }
    fn number(&mut self, value: i64) -> Result<(), Error> { append_integer(&mut self.bytes, value, self.limit) }
    fn string_argument(&mut self, bytes: &[u8]) -> Result<(), Error> {
        self.bytes(b"'")?;
        let hex = b"0123456789ABCDEF";
        for &byte in &bytes[..bytes.len().min(STRING_PARAM_LIMIT)] {
            match byte {
                b'\\' => self.bytes(b"\\\\")?,
                b'\n' => self.bytes(b"\\n")?,
                b'\r' => self.bytes(b"\\r")?,
                b'\t' => self.bytes(b"\\t")?,
                11 => self.bytes(b"\\v")?,
                12 => self.bytes(b"\\f")?,
                27 => self.bytes(b"\\e")?,
                32..=126 => self.bytes(&[byte])?,
                _ => self.bytes(&[b'\\', b'x', hex[usize::from(byte >> 4)], hex[usize::from(byte & 15)]])?,
            }
        }
        if bytes.len() > STRING_PARAM_LIMIT { self.bytes(b"...")?; }
        self.bytes(b"'")
    }

    fn argument(&mut self, value: &Value, layout: &Layout, heap: &Heap) -> Result<(), Error> {
        match heap.dereference(value)? {
            Value::Array(_) => self.bytes(b"Array"),
            Value::Object(id) => {
                let name = object_name(heap, *id, Some(layout), &[])?;
                self.bytes(b"Object(")?;
                self.bytes(name)?;
                self.bytes(b")")
            }
            value => self.scalar_argument(value),
        }
    }

    fn scalar_argument(&mut self, value: &Value) -> Result<(), Error> {
        match value {
            Value::Undefined | Value::Null => self.bytes(b"NULL"),
            Value::Int(value) => self.number(*value),
            Value::Bool(true) => self.bytes(b"true"),
            Value::Bool(false) => self.bytes(b"false"),
            Value::Bytes(bytes) => self.string_argument(bytes.as_bytes()),
            Value::Float(value) => {
                let text = FloatText::new(*value)?;
                let raw = text.bytes();
                if let Some(split) = raw.iter().position(|&b| b == b'e' || b == b'E') {
                    let mantissa = &raw[..split];
                    self.bytes(mantissa)?;
                    if !mantissa.contains(&b'.') { self.bytes(b".0")?; }
                    self.bytes(b"E")?;
                    if !matches!(raw.get(split + 1), Some(b'-' | b'+')) { self.bytes(b"+")?; }
                    self.bytes(&raw[split + 1..])
                } else {
                    self.bytes(raw)?;
                    if value.is_finite() && !raw.contains(&b'.') { self.bytes(b".0")?; }
                    Ok(())
                }
            }
            _ => Err(Error::UnsupportedValue),
        }
    }

    fn frame(&mut self, index: usize, file: &[u8], line: u32) -> Result<(), Error> {
        self.bytes(b"#")?;
        self.number(i64::try_from(index).map_err(|_|Error::ResourceLimit)?)?;
        self.bytes(b" ")?;
        self.bytes(file)?;
        self.bytes(b"(")?;
        self.number(i64::from(line))?;
        self.bytes(b"): ")
    }
}

fn write_closure_name(text: &mut Text, identity: &ClosureIdentity, source: Source<'_>, stack: bool) -> Result<(), Error> {
    let owner = identity.lexical_class.map(|class| {
        source.layout.classes.get(class).map(ByteString::as_bytes).ok_or(Error::InvalidProgram)
    }).transpose()?;
    write_closure_name_parts(text, identity, source.file, owner, stack)
}

fn write_closure_name_parts(
    text: &mut Text, identity: &ClosureIdentity, file: &[u8], owner: Option<&[u8]>, stack: bool,
) -> Result<(), Error> {
    if let Some(owner) = owner {
        text.bytes(owner)?;
        text.bytes(if stack && identity.bound_this { b"->" } else { b"::" })?;
    }
    for _ in &identity.lines { text.bytes(b"{closure:")?; }
    text.bytes(identity.root.as_ref().map_or(file, ByteString::as_bytes))?;
    for line in &identity.lines {
        text.bytes(b":")?;
        text.number(i64::from(*line))?;
        text.bytes(b"}")?;
    }
    Ok(())
}

pub(crate) fn generator_closure_label(
    identity: &ClosureIdentity, file: &[u8], owner: Option<&[u8]>, limit: usize,
) -> Result<ByteString, Error> {
    let mut text = Text::new(TRACE_LIMIT.min(limit));
    write_closure_name_parts(&mut text, identity, file, owner, false)?;
    Ok(ByteString::from_bytes(&text.bytes, limit)?)
}

pub(super) fn closure_name(body: &Body, source: Source<'_>, limit: usize, work: &mut usize) -> Result<Option<ByteString>, Error> {
    let Some(identity) = &body.closure_identity else { return Ok(None); };
    let mut text = Text::new(TRACE_LIMIT.min(*work).min(limit));
    write_closure_name(&mut text, identity, source, false)?;
    super::exceptions::charge(work, text.bytes.len())?;
    Ok(Some(ByteString::from_bytes(&text.bytes, limit)?))
}

pub(super) struct Active<'a> {
    pub body: Option<usize>,
    pub pc: usize,
    pub slots: &'a PackedValues,
}

#[cold]
pub(super) fn capture(
    source: Source<'_>, active: Active<'_>, stack: &[SavedFrame<'_>], heap: &Heap,
    builtin: Option<(&[u8], &[&Value])>, remaining: &mut usize,
) -> Result<Trace, Error> {
    capture_with_options(source,active,stack,heap,builtin,remaining,None)
}
pub(super) fn capture_with_options(
    source: Source<'_>, active: Active<'_>, stack: &[SavedFrame<'_>], heap: &Heap,
    builtin: Option<(&[u8], &[&Value])>, remaining: &mut usize, print:Option<(bool,usize)>,
) -> Result<Trace, Error> {
    let mut line = site(source.layout, active.body, active.pc).map_or(0, |site| site.line);
    // Internal constructors report the invoking frame, not the generated body.
    if source.layout.internal_class && active.body.and_then(|i|source.layout.bodies.get(i)).and_then(|b|b.class)
        .and_then(|c|source.layout.classes.get(c)).is_some_and(|n|n.as_bytes()==b"Deprecated"){
        if let Some(caller)=stack.last(){
            line=site(source.layout,caller.trace_body,caller.resume.saturating_sub(1)).map_or(line,|s|s.line);
        }
    }
    let limit = TRACE_LIMIT.min(*remaining);
    let show_arguments = match print {
        Some((ignore, _)) => !ignore,
        None => !source.settings.is_some_and(crate::ini::Settings::ignores_exception_arguments),
    };
    if stack.is_empty() && builtin.is_none() {
        // Keep both limits even though the root frame needs no owned bytes.
        crate::memory::checked_end(0, MAIN_FRAME.len(), limit)?;
        super::exceptions::charge(remaining, MAIN_FRAME.len() + 32)?;
        return Ok(Trace { severity:1, filename:None, line, frames: Vec::new(), argument_type_failure: false });
    }
    let mut text = Text::new(limit);
    let mut index = 0;
    if let Some((name, args)) = builtin {
        text.frame(index, source.file, line)?;
        text.bytes(name)?;
        text.bytes(b"(")?;
        if show_arguments {
            for (position, argument) in args.iter().enumerate() {
                if position != 0 { text.bytes(b", ")?; }
                text.argument(argument, source.layout, heap)?;
            }
        }
        text.bytes(b")\n")?;
        index += 1;
    }
    let (mut current, mut slots) = (active.body, active.slots);
    for caller in stack.iter().rev().take(print.map_or(usize::MAX,|(_,n)|n)) {
        let body = source.layout.bodies.get(current.ok_or(Error::InvalidProgram)?).ok_or(Error::InvalidProgram)?;
        let call_pc = caller.resume.checked_sub(1).ok_or(Error::InvalidProgram)?;
        let location = site(source.layout, caller.trace_body, call_pc).ok_or(Error::InvalidProgram)?;
        let fiber_callback=source.layout.internal_class && body.name.as_bytes().eq_ignore_ascii_case(b"advance") &&
            body.class.and_then(|c|source.layout.classes.get(c)).is_some_and(|name|name.as_bytes()==b"Fiber");
        let internal=fiber_callback || matches!(caller.code.get(call_pc),Some(super::Instruction::RequestCall{..}|super::Instruction::Drain{shutdown:true,..}));
        if internal {
            text.bytes(b"#")?;
            text.number(i64::try_from(index).map_err(|_|Error::ResourceLimit)?)?;
            text.bytes(b" [internal function]: ")?;
        } else {text.frame(index, source.file, location.line)?;}
        if fiber_callback {
            text.bytes(b"{closure:")?;
            text.bytes(source.file)?;
            text.bytes(b":")?;
            text.number(i64::from(body.sites.first().ok_or(Error::InvalidProgram)?.line))?;
            text.bytes(b"}")?;
        } else if let Some(identity) = &body.closure_identity {
            write_closure_name(&mut text, identity, source, true)?;
        } else {
            if let Some(class) = body.class {
                let class = source.layout.classes.get(class).ok_or(Error::InvalidProgram)?;
                text.bytes(class.as_bytes())?;
                text.bytes(if body.is_static { b"::" } else { b"->" })?;
            }
            text.bytes(source.layout.display_name(body))?;
        }
        text.bytes(b"(")?;
        if show_arguments {
        let first = usize::from(body.class.is_some() && !body.is_static);
        let fixed = body.params.checked_sub(first + usize::from(body.variadic)).ok_or(Error::InvalidProgram)?;
        // RequestCall reuses a fixed buffer across callbacks. Only its live
        // prefix belongs to the current invocation, even for extra arguments.
        let runtime_args = match caller.code.get(call_pc) {
            Some(super::Instruction::RequestCall { args, .. }) =>
                Some(args.get(..caller.request_argc).ok_or(Error::InvalidProgram)?),
            Some(super::Instruction::HandlerCall { args, .. }) => Some(args.as_slice()),
            Some(super::Instruction::DynamicCall{args,..}) if body.closure_identity.is_some()=>
                Some(args.get(args.len().saturating_sub(location.supplied)..).ok_or(Error::InvalidProgram)?),
            _ => None,
        };
        let supplied = if fiber_callback{0}else{runtime_args.map_or(location.supplied, |args| args.len()).min(fixed)};
        for i in 0..supplied {
            if i != 0 { text.bytes(b", ")?; }
            text.argument(slots.get(first + i).ok_or(Error::InvalidSlot)?, source.layout, heap)?;
        }
        // PHP also exposes extra positional arguments passed by the runtime.
        if !body.variadic {
            if let Some(args) = runtime_args {
                for (i,slot) in args.iter().enumerate().skip(supplied) {
                    if i!=0 {text.bytes(b", ")?;}
                    text.argument(caller.slots.get(*slot).ok_or(Error::InvalidSlot)?,source.layout,heap)?;
                }
            }
        }
        if body.variadic {
            let rest = slots.get(first + fixed).ok_or(Error::InvalidSlot)?;
            if let Value::Array(args) = rest {
                for i in 0..args.len() {
                    let (key, value) = args.entry(i).ok_or(Error::InvalidProgram)?;
                    if i != 0 || supplied != 0 { text.bytes(b", ")?; }
                    if let Some(name) = key.as_bytes() {
                        text.bytes(name)?;
                        text.bytes(b": ")?;
                    }
                    text.argument(value, source.layout, heap)?;
                }
            }
        }
        }
        text.bytes(b")\n")?;
        index += 1;
        current = caller.trace_body;
        slots = &caller.slots;
    }
    if print.is_none(){
        text.bytes(b"#")?;
        text.number(i64::try_from(index).map_err(|_|Error::ResourceLimit)?)?;
        text.bytes(b" {main}")?;
    }
    super::exceptions::charge(remaining, text.bytes.len().checked_add(32).ok_or(Error::ResourceLimit)?)?;
    Ok(Trace { severity:1, filename:None, line, frames: text.bytes, argument_type_failure: false })
}

pub(super) fn main_trace(source: Source<'_>, pc: usize) -> Trace {
    Trace { severity:1, filename:None, line: site(source.layout, None, pc).map_or(0, |site| site.line), frames: Vec::new(), argument_type_failure: false }
}

fn header(
    text: &mut Text, class: ThrowableClass, message: &[u8], file: &[u8], trace: Option<&Trace>,
) -> Result<(), Error> {
    let mut line = [0; 20];
    let line = integer_bytes(i64::from(trace.map_or(0, |entry| entry.line)), &mut line);
    let class = class.name().as_bytes();
    let separator: &[u8] = if message.is_empty() { b"" } else { b": " };
    let file_prefix: &[u8] = if trace.is_some_and(|entry| entry.argument_type_failure) {
        b" and defined in "
    } else {
        b" in "
    };
    let line_prefix = b":";
    let (stack, calls) = match trace {
        Some(entry) if !entry.frames.is_empty() => (STACK_HEADING, entry.frames.as_slice()),
        _ => (MAIN_STACK, &[][..]),
    };
    // The class, decimal line and literal fragments have fixed maximum lengths.
    let fixed = class.len() + separator.len() + file_prefix.len() + line_prefix.len() + line.len() + stack.len();
    let bytes = [message, file, calls].iter().try_fold(fixed, |len, part| {
        crate::memory::checked_end(len, part.len(), text.limit)
    })?;
    crate::memory::reserve(&mut text.bytes, bytes, text.limit)?;
    for part in [class, separator, message, file_prefix, file, line_prefix, line, stack, calls] {
        text.bytes.extend_from_slice(part);
    }
    Ok(())
}

pub(super) fn as_string(
    trace: Option<&Trace>, main: &mut Option<ByteString>, limit: usize, remaining: &mut usize,
) -> Result<ByteString, Error> {
    if let Some(trace) = trace.filter(|trace| !trace.frames.is_empty()) {
        super::exceptions::charge(remaining, trace.frames.len())?;
        return Ok(ByteString::from_bytes(&trace.frames, limit)?);
    }

    super::exceptions::charge(remaining, MAIN_FRAME.len())?;
    if let Some(value) = main.as_ref().filter(|value| value.limit() == limit) {
        return Ok(value.share());
    }
    let value = ByteString::from_bytes(MAIN_FRAME, limit)?;
    *main = Some(value.share());
    Ok(value)
}

/// The source name and string limit are fixed for this execution.
pub(super) struct FileString<'a> {
    bytes: &'a [u8],
    limit: usize,
    value: Option<ByteString>,
}

impl<'a> FileString<'a> {
    pub(super) fn new(bytes: &'a [u8], limit: usize) -> Self {
        Self { bytes, limit, value: None }
    }

    pub(super) fn read(&mut self) -> Result<ByteString, crate::DataError> {
        if let Some(value) = &self.value {
            return Ok(value.share());
        }
        let value = ByteString::from_bytes(self.bytes, self.limit)?;
        self.value = Some(value.share());
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::DataError;

    #[test]
    fn file_string_is_lazy_bounded_and_isolates_mutation() {
        let path = b"/src/\xff.php";
        let mut source = FileString::new(path, path.len());
        assert!(source.value.is_none());
        let mut first = source.read().unwrap();
        let second = source.read().unwrap();
        assert!(first.shares_storage(&second));
        first.set_byte(0, b'!').unwrap();
        assert!(!first.shares_storage(&second));
        assert_eq!(second.as_bytes(), path);
        assert_eq!(first.append(b"x"), Err(DataError::LimitExceeded));
        drop(source);
        assert_eq!(second.as_bytes(), path);

        let mut too_long = FileString::new(path, path.len() - 1);
        assert!(matches!(too_long.read(), Err(DataError::LimitExceeded)));
        assert!(too_long.value.is_none());
    }

    #[test]
    fn main_capture_preserves_limits_and_uses_static_frame() {
        let layout = Layout {internal_class:false,strict_types:false,generators:Vec::new(),anonymous:Vec::new(),enum_mask:0,hook_names:Vec::new(),
            main: vec![Site { direct:false,quiet_undefined_receiver:false,called_class:None,pc: 4, line: 7, supplied: 0 }],
            bodies: Vec::new(),
            classes: Vec::new(),
            variables: Vec::new(),
            authority: super::super::class_authority::Authority::empty(),
        };
        let source = Source { layout: &layout, file: b"source.php", php_fatal: true, settings: None };
        let slots = PackedValues::new(1);
        let heap = Heap::new(1, 1, 1);
        let capture_main = |remaining: &mut usize| {
            capture(source, Active { body: None, pc: 4, slots: &slots }, &[], &heap, None, remaining)
        };

        let mut remaining = 8;
        assert!(matches!(capture_main(&mut remaining), Err(Error::Data(DataError::LimitExceeded))));
        assert_eq!(remaining, 8);
        remaining = 40;
        assert!(matches!(capture_main(&mut remaining), Err(Error::ResourceLimit)));
        assert_eq!(remaining, 40);
        remaining = 41;
        let trace = capture_main(&mut remaining).unwrap();
        assert_eq!(remaining, 0);
        assert_eq!(trace.line, 7);
        assert_eq!(trace.frames.capacity(), 0);
        let mut remaining = MAIN_FRAME.len();
        let string = as_string(Some(&trace), &mut None, MAIN_FRAME.len(), &mut remaining).unwrap();
        assert_eq!(string.as_bytes(), b"#0 {main}");
        assert_eq!(remaining, 0);
    }

    #[test]
    fn main_trace_string_shares_storage_but_charges_every_read() {
        let mut main = None;
        let mut remaining = 27;
        let mut first = as_string(None, &mut main, 10, &mut remaining).unwrap();
        let second = as_string(None, &mut main, 10, &mut remaining).unwrap();
        assert!(first.shares_storage(&second));
        first.set_byte(0, b'!').unwrap();
        assert_eq!(second.as_bytes(), b"#0 {main}");
        assert!(!first.shares_storage(&second));
        assert_eq!(remaining, 9);
        assert!(matches!(as_string(None, &mut main, 8, &mut remaining), Err(Error::Data(DataError::LimitExceeded))));
        assert_eq!(remaining, 0);
        assert!(main.as_ref().unwrap().shares_storage(&second));
        assert!(matches!(as_string(None, &mut main, 10, &mut remaining), Err(Error::ResourceLimit)));
    }

    #[test]
    fn operand_message_shares_when_read_and_isolates_mutation() {
        let expected = b"Unsupported operand types: array * int";
        let mut heap = Heap::new(2, 0, 10);
        let left = Value::Array(crate::PhpArray::new(1));
        let right = Value::Int(2);
        let limit = 128;
        let message = operand_type_message(b"*", &left, &right, &heap, None, &[], limit).unwrap();
        let original = message.share();
        let id = heap.new_throwable(ThrowableClass::TypeError, Some(message), 0, None).unwrap();
        let data = heap.throwable(id).unwrap().unwrap();
        let mut read = data.message(limit).unwrap();
        assert_eq!(read.as_bytes(), expected);
        assert!(read.shares_storage(&original));
        read.set_byte(0, b'u').unwrap();
        assert!(!read.shares_storage(&original));
        assert_eq!(data.raw_message(), expected);

        let limit = expected.len() - 1;
        let message = operand_type_message(b"*", &left, &right, &heap, None, &[], limit).unwrap();
        let id = heap.new_throwable(ThrowableClass::TypeError, Some(message), 0, None).unwrap();
        let data = heap.throwable(id).unwrap().unwrap();
        assert_eq!(data.raw_message(), expected);
        assert!(matches!(data.message(limit), Err(DataError::LimitExceeded)));
    }

    #[test]
    fn render_charges_outer_and_causes_before_rendering_in_order() {
        let mut heap = Heap::new(2, 0, 10);
        let cause = heap.new_throwable(ThrowableClass::Exception, None, 0, None).unwrap();
        let outer = heap.new_throwable(ThrowableClass::TypeError, None, 0, Some(cause)).unwrap();
        let single = b"Exception in x.php:0\nStack trace:\n#0 {main}";
        let chain = b"Exception in x.php:0\nStack trace:\n#0 {main}\n\nNext TypeError in x.php:0\nStack trace:\n#0 {main}";

        let mut remaining = single.len() + 1;
        assert_eq!(render(&heap, cause, b"x.php", false, single.len(), &mut remaining).unwrap(), single);
        assert_eq!(remaining, 0);
        remaining = chain.len() + 2;
        assert_eq!(render(&heap, outer, b"x.php", false, chain.len(), &mut remaining).unwrap(), chain);
        assert_eq!(remaining, 0);

        remaining = 1;
        assert!(matches!(render(&heap, outer, b"x.php", false, chain.len(), &mut remaining), Err(Error::ResourceLimit)));
        assert_eq!(remaining, 0);
        remaining = chain.len() + 2;
        assert!(matches!(
            render(&heap, outer, b"x.php", false, chain.len() - 1, &mut remaining),
            Err(Error::Data(DataError::LimitExceeded)),
        ));
        assert_eq!(remaining, chain.len());
    }

    #[test]
    fn render_preserves_order_and_work_across_inline_capacity() {
        let mut heap = Heap::new(6, 0, 20);
        let mut previous = None;
        let mut expected = Vec::new();
        for byte in b"123456" {
            let message = ByteString::from_bytes(&[*byte], 1).unwrap();
            previous = Some(heap.new_throwable(ThrowableClass::Exception, Some(message), 0, previous).unwrap());
            if !expected.is_empty() { expected.extend_from_slice(b"\n\nNext "); }
            expected.extend_from_slice(b"Exception: ");
            expected.push(*byte);
            expected.extend_from_slice(b" in x.php:0\nStack trace:\n#0 {main}");
        }
        let outer = previous.unwrap();
        let mut remaining = expected.len() + 6;
        assert_eq!(render(&heap, outer, b"x.php", false, expected.len(), &mut remaining).unwrap(), expected);
        assert_eq!(remaining, 0);

        remaining = 4;
        assert!(matches!(render(&heap, outer, b"x.php", false, expected.len(), &mut remaining), Err(Error::ResourceLimit)));
        assert_eq!(remaining, 0);
    }
}

#[cold]
pub(super) fn render(
    heap: &Heap, id: ObjectId, file: &[u8], fatal: bool, limit: usize, remaining: &mut usize,
) -> Result<Vec<u8>, Error> {
    const INLINE_CAUSES: usize = 4;
    super::exceptions::charge(remaining, 1)?;
    let root = heap.throwable(id)?.ok_or(Error::InvalidProgram)?;
    let mut inline = [(id, root); INLINE_CAUSES];
    let mut inline_len = 1;
    let mut overflow = Vec::new();
    let mut previous = root.previous();
    while let Value::Object(node) = previous {
        super::exceptions::charge(remaining, 1)?;
        let data = heap.throwable(node)?.ok_or(Error::InvalidProgram)?;
        if let Some(slot) = inline.get_mut(inline_len) {
            *slot = (node, data);
            inline_len += 1;
        } else {
            crate::memory::reserve(&mut overflow, 1, super::MAX_IDENTITY_NODES - INLINE_CAUSES)?;
            overflow.push(node);
        }
        previous = data.previous();
    }
    let mut text = Text::new(limit.min(TRACE_LIMIT).min(*remaining));
    if fatal && heap.throwable(id)?.is_some_and(|data|data.class()==ThrowableClass::ParseError) {
        let data=heap.throwable(id)?.ok_or(Error::InvalidProgram)?;
        text.bytes(b"\nParse error: ")?;
        text.bytes(data.raw_message())?;
        text.bytes(b" in ")?;
        text.bytes(file)?;
        text.bytes(b" on line ")?;
        text.number(i64::from(heap.throwable_trace(id).map_or(0,|t|t.line)))?;
        text.bytes(b"\n")?;
        super::exceptions::charge(remaining,text.bytes.len())?;
        return Ok(text.bytes);
    }
    if fatal { text.bytes(b"\nFatal error: Uncaught ")?; }
    let older = overflow.into_iter().rev().map(|node| {
        let data = heap.throwable(node)?.ok_or(Error::InvalidProgram)?;
        Ok::<_, Error>((node, data))
    });
    let newer = inline[..inline_len].iter().rev().copied().map(Ok);
    for (i, entry) in older.chain(newer).enumerate() {
        let (node, data) = entry?;
        if i > 0 { text.bytes(b"\n\nNext ")?; }
        let message = data.raw_message();
        let trace=heap.throwable_trace(node);
        let origin=trace.and_then(|t|t.filename.as_ref()).map_or(file,ByteString::as_bytes);
        header(&mut text,data.class(),message,origin,trace)?;
    }
    if fatal {
        text.bytes(b"\n  thrown in ")?;
        text.bytes(heap.throwable_trace(id).and_then(|t|t.filename.as_ref()).map_or(file,ByteString::as_bytes))?;
        text.bytes(b" on line ")?;
        text.number(i64::from(heap.throwable_trace(id).map_or(0, |trace| trace.line)))?;
        text.bytes(b"\n")?;
    }
    super::exceptions::charge(remaining, text.bytes.len())?;
    Ok(text.bytes)
}

pub(super) fn object_name<'a>(
    heap: &Heap, id: ObjectId, layout: Option<&'a Layout>, classes: &'a [super::Class],
) -> Result<&'a [u8], Error> {
    if let Some(data) = heap.throwable(id)? {
        return Ok(data.class().name().as_bytes());
    }
    if heap.closure_function(id)?.is_some() { return Ok(b"Closure"); }
    let tag = heap.object_class(id)?;
    if tag == 0 { return Ok(b"stdClass"); }
    let index = usize::from(tag) - 1;
    let name = if let Some(layout) = layout { layout.classes.get(index) }
               else { classes.get(index).map(|class| &class.name) };
    name.map(ByteString::as_bytes).ok_or(Error::InvalidProgram)
}

/// Build a mismatch description without retaining any PHP data in a diagnostic.
pub(super) fn return_type_message(
    owner: Option<&[u8]>, function: &[u8], expected: &[u8], never: bool, value: Option<&Value>, heap: &Heap,
    layout: &Layout, classes: &[super::Class], string_limit: usize, work: &mut usize,
) -> Result<ByteString, Error> {
    let (owner, separator, callable): (&[u8], &[u8], &[u8]) = match owner {
        Some(name) => (name, b"::", b"method"),
        None => (b"", b"", b"function"),
    };
    let bytes: ByteString = if never && value.is_none() {
        ByteString::from_slices(
            &[owner, separator, function, b"(): never-returning ", callable, b" must not implicitly return"],
            TRACE_LIMIT.min(*work), string_limit,
        )?
    } else {
        let actual: &[u8] = match value {
            None => b"none",
            Some(Value::Null) => b"null",
            Some(Value::Bool(true)) => b"true",
            Some(Value::Bool(false)) => b"false",
            Some(Value::Int(_)) => b"int",
            Some(Value::Float(_)) => b"float",
            Some(Value::Bytes(_)) => b"string",
            Some(Value::Array(_)) => b"array",
            Some(Value::Object(id)) => object_name(heap, *id, Some(layout), classes)?,
            _ => return Err(Error::InvalidProgram),
        };
        ByteString::from_slices(
            &[owner, separator, function, b"(): Return value must be of type ", expected, b", ", actual, b" returned"],
            TRACE_LIMIT.min(*work), string_limit,
        )?
    };
    super::exceptions::charge(work, bytes.len())?;
    Ok(bytes)
}

pub(super) fn parameter_type_message(
    source: Source<'_>, body: usize, argument: usize, name: Option<&[u8]>, expected: &[u8],
    value: &Value, call_line: u32, heap: &Heap, classes: &[super::Class], limit: usize,
    work: &mut usize,
) -> Result<ByteString, Error> {
    let body = source.layout.bodies.get(body).ok_or(Error::InvalidProgram)?;
    let (owner, separator): (&[u8], &[u8]) = match body.class {
        Some(class) => (source.layout.classes.get(class).ok_or(Error::InvalidProgram)?.as_bytes(), b"::"),
        None => (b"", b""),
    };
    let given = match value {
        Value::Null => b"null".as_slice(),
        Value::Bool(true) => b"true",
        Value::Bool(false) => b"false",
        Value::Int(_) => b"int",
        Value::Float(_) => b"float",
        Value::Bytes(_) => b"string",
        Value::Array(_) => b"array",
        Value::Object(id) => object_name(heap, *id, Some(source.layout), classes)?,
        _ => return Err(Error::InvalidProgram),
    };
    let mut number_buffer = [0; 20];
    let mut line_buffer = [0; 20];
    let number = integer_bytes(i64::try_from(argument).map_err(|_| Error::InvalidProgram)?, &mut number_buffer);
    let line = integer_bytes(i64::from(call_line), &mut line_buffer);
    let (name_start, name, name_end): (&[u8], &[u8], &[u8]) = match name {
        Some(name) => (b" ($", name, b")"),
        None => (b"", b"", b""),
    };
    let closure = closure_name(body, source, limit, work)?;
    let name_for_error = closure.as_ref().map_or(source.layout.display_name(body), ByteString::as_bytes);
    let message = ByteString::from_slices(
        &[owner, separator, name_for_error, b"(): Argument #", number, name_start, name, name_end,
            b" must be of type ", expected, b", ", given, b" given, called in ", source.file, b" on line ", line],
        TRACE_LIMIT.min(*work), limit,
    )?;
    super::exceptions::charge(work, message.len())?;
    Ok(message)
}

pub(super) fn operand_type_message(
    symbol: &[u8], left: &Value, right: &Value, heap: &Heap, layout: Option<&Layout>, classes: &[super::Class],
    string_limit: usize,
) -> Result<ByteString, Error> {
    fn name<'a>(
        value: &Value, heap: &Heap, layout: Option<&'a Layout>, classes: &'a [super::Class],
    ) -> Result<&'a [u8], Error> {
        Ok(match value {
            Value::Null => b"null",
            Value::Bool(_) => b"bool",
            Value::Int(_) => b"int",
            Value::Float(_) => b"float",
            Value::Bytes(_) => b"string",
            Value::Array(_) => b"array",
            Value::Object(id) => object_name(heap, *id, layout, classes)?,
            _ => return Err(Error::InvalidProgram),
        })
    }

    const LIMIT: usize = 2 * super::MAX_CLASS_NAME + 40;
    let left = name(left, heap, layout, classes)?;
    let right = name(right, heap, layout, classes)?;
    Ok(ByteString::from_slices(
        &[b"Unsupported operand types: ", left, b" ", symbol, b" ", right], LIMIT, string_limit,
    )?)
}

pub(super) fn bitwise_not_message(
    value: &Value, heap: &Heap, layout: Option<&Layout>, classes: &[super::Class], string_limit: usize,
) -> Result<ByteString, Error> {
    let name = match value {
        Value::Null => b"null".as_slice(),
        Value::Bool(true) => b"true",
        Value::Bool(false) => b"false",
        Value::Array(_) => b"array",
        Value::Object(id) => object_name(heap, *id, layout, classes)?,
        _ => return Err(Error::UnsupportedOperands),
    };
    Ok(ByteString::from_slices(
        &[b"Cannot perform bitwise not on ", name], super::MAX_CLASS_NAME + 32, string_limit,
    )?)
}

pub(super) fn update_type_message(
    operation: &[u8], value: &Value, heap: &Heap, layout: Option<&Layout>,
    classes: &[super::Class], string_limit: usize,
) -> Result<ByteString, Error> {
    let name = match value {
        Value::Array(_) => b"array".as_slice(),
        Value::Object(id) => object_name(heap, *id, layout, classes)?,
        _ => return Err(Error::UnsupportedValue),
    };
    Ok(ByteString::from_slices(
        &[b"Cannot ", operation, b" ", name], super::MAX_CLASS_NAME + 24, string_limit,
    )?)
}

/// Format the live match subject without traversing array elements or object fields.
pub(super) fn match_message(
    value: &Value, heap: Option<&Heap>, layout: Option<&Layout>, classes: &[super::Class],
) -> Result<ByteString, Error> {
    // A diagnostic is independent of the script's string allocation limit,
    // with a fixed bound covering a class name or 15 escaped string bytes.
    const LIMIT: usize = 2*super::MAX_CLASS_NAME + 100;
    let mut text = Text::new(LIMIT);
    text.bytes(b"Unhandled match case ")?;
    match value {
        Value::Array(_) => text.bytes(b"of type array")?,
        Value::Object(id) => {
            let heap=heap.ok_or(Error::InvalidProgram)?;
            let name = object_name(heap, *id, layout, classes)?;
            let tag=heap.object_class(*id)?;
            if tag>0 && tag<=64 && layout.is_some_and(|l|l.enum_mask&(1u64<<(tag-1))!=0) {
                let Some(Value::Bytes(case))=heap.property(*id,b"name")? else{return Err(Error::InvalidProgram)};
                text.bytes(name)?;
                text.bytes(b"::")?;
                text.bytes(case.as_bytes())?;
            }else{
                text.bytes(b"of type ")?;
                text.bytes(name)?;
            }
        }
        value => text.scalar_argument(value)?,
    }
    Ok(ByteString::from_bytes(&text.bytes, LIMIT)?)
}

pub(super) fn numeric_fatal(
    class: ThrowableClass, message: &[u8], source: Source<'_>, pc: usize,
) -> Result<Vec<u8>, Error> {
    let trace = main_trace(source, pc);
    let mut text = Text::new(TRACE_LIMIT);
    text.bytes(b"\nFatal error: Uncaught ")?;
    header(&mut text, class, message, source.file, Some(&trace))?;
    text.bytes(b"\n  thrown in ")?;
    text.bytes(source.file)?;
    text.bytes(b" on line ")?;
    text.number(i64::from(trace.line))?;
    text.bytes(b"\n")?;
    Ok(text.bytes)
}

impl Layout {
    pub(super) fn display_name<'a>(&'a self,body:&'a Body)->&'a [u8]{
        if body.class.is_some(){
            if let Some((_,label))=self.hook_names.iter().find(|(method,_)|*method==body.name.as_bytes()){
                return label.as_bytes()
            }
        }
        body.name.as_bytes()
    }
    pub(super) fn generator(&self, tag:u16)->Option<&ByteString>{
        let index=usize::from(tag).checked_sub(1)?;
        self.generators.iter().find(|(i,_)|*i==index).map(|(_,name)|name)
    }
}
