//! Ordered nonfatal PHP diagnostics. Render only when the request displays them.
use super::{float_text::FloatText, integer_bytes, trace, ArrayKey, Error, Value};
use crate::ini::Settings;

#[derive(Clone, Copy)]
pub(super) struct Context<'a> {
    pub source: trace::Source<'a>,
    pub body: Option<usize>,
    pub pc: usize,
}

impl Context<'_> {
    fn visible(self) -> bool {
        self.source.settings.is_some_and(|settings| settings.displays(Settings::E_WARNING))
    }

    #[cold]
    #[inline(never)]
    pub fn undefined(self, slot: usize, output: &mut Vec<u8>, limit: usize) -> Result<(), Error> {
        let name = trace::variable(self.source.layout, self.body, slot).ok_or(Error::UndefinedSlot)?;
        if self.visible() { self.warning(output, limit, &[b"Undefined variable $", name])?; }
        Ok(())
    }

    #[cold]
    pub fn missing_key(self, key: &ArrayKey, output: &mut Vec<u8>, limit: usize) -> Result<(), Error> {
        if let Some(index) = key.as_int() {
            let mut buf = [0; 20];
            self.warning(output, limit, &[b"Undefined array key ", integer_bytes(index, &mut buf)])?;
        } else {
            let bytes = key.as_bytes().ok_or(Error::InvalidProgram)?;
            let name = bytes.split(|&byte| byte == 0).next().unwrap_or_default();
            self.warning(output, limit, &[b"Undefined array key \"", name, b"\""])?;
        }
        Ok(())
    }

    #[cold]
    pub fn missing_offset(self, index: i64, output: &mut Vec<u8>, limit: usize) -> Result<(), Error> {
        let mut buf = [0; 20];
        self.warning(output, limit, &[b"Uninitialized string offset ", integer_bytes(index, &mut buf)])
    }

    #[cold]
    pub fn scalar_offset(self, value: &Value, output: &mut Vec<u8>, limit: usize) -> Result<Value, Error> {
        let name: &[u8] = match value {
            Value::Null => b"null",
            Value::Bool(_) => b"bool",
            Value::Int(_) => b"int",
            Value::Float(_) => b"float",
            _ => return Err(Error::UnsupportedOperands),
        };
        if self.visible() { self.warning(output, limit, &[b"Trying to access array offset on ", name])?; }
        Ok(Value::Null)
    }

    pub(super) fn missing_property(self, class: &[u8], name: &[u8], output: &mut Vec<u8>, limit: usize) -> Result<(), Error> {
        if self.visible() { self.warning(output, limit, &[b"Undefined property: ", class, b"::$", name])?; }
        Ok(())
    }

    pub(super) fn scalar_property(self, value: &Value, name: &[u8], output: &mut Vec<u8>, limit: usize) -> Result<(), Error> {
        let kind=Self::receiver_name(value)?;
        if self.visible() { self.warning(output, limit, &[b"Attempt to read property \"", name, b"\" on ", kind])?; }
        Ok(())
    }

    pub(super) fn receiver_name(value:&Value)->Result<&'static [u8],Error>{
        Ok(match value {
            Value::Null => b"null",
            Value::Bool(true) => b"true",
            Value::Bool(false) => b"false",
            Value::Int(_) => b"int",
            Value::Float(_) => b"float",
            Value::Bytes(_) => b"string",
            Value::Array(_) => b"array",
            _ => return Err(Error::UnsupportedOperands),
        })
    }

    pub(super) fn non_numeric(self, output: &mut Vec<u8>, limit: usize) -> Result<(), Error> {
        if self.visible() { self.warning(output, limit, &[b"A non-numeric value encountered"])?; }
        Ok(())
    }

    pub(super) fn invalid_foreach(self, value: &Value, output: &mut Vec<u8>, limit: usize) -> Result<(), Error> {
        let name: &[u8] = match value {
            Value::Null => b"null",
            Value::Bool(_) => b"bool",
            Value::Int(_) => b"int",
            Value::Float(_) => b"float",
            Value::Bytes(_) => b"string",
            _ => return Err(Error::UnsupportedOperands),
        };
        if self.visible() {
            self.warning(output, limit, &[b"foreach() argument must be of type array|object, ", name, b" given"])?;
        }
        Ok(())
    }

    pub(super) fn warning(self, output: &mut Vec<u8>, limit: usize, message: &[&[u8]]) -> Result<(), Error> {
        self.render(output, limit, b"\nWarning: ", message)
    }

    pub(super) fn constant_redefinition(self, name: &[u8], output: &mut Vec<u8>, limit: usize) -> Result<(), Error> {
        if self.visible() {
            let printable = name.split(|&byte| byte == 0).next().unwrap_or_default();
            self.warning(output, limit, &[b"Constant ", printable, b" already defined"])?;
        }
        Ok(())
    }

    pub(super) fn constant_case_insensitive(self, output: &mut Vec<u8>, limit: usize) -> Result<(), Error> {
        if self.visible() {
            self.warning(output, limit, &[b"define(): Argument #3 ($case_insensitive) is ignored since declaration of case-insensitive constants is no longer supported"])?;
        }
        Ok(())
    }

    pub(super) fn null_builtin_argument(
        self, function: &[u8], number: &[u8], parameter: &[u8], expected: &[u8], output: &mut Vec<u8>, limit: usize,
    ) -> Result<(), Error> {
        if self.source.settings.is_some_and(|settings| settings.displays(Settings::E_DEPRECATED)) {
            self.deprecated(output, limit, &[function, b"(): Passing null to parameter #", number,
                b" ($", parameter, b") of type ", expected, b" is deprecated"])?;
        }
        Ok(())
    }

    pub(super) fn integer_precision_loss(
        self, original: &Value, number: f64, output: &mut Vec<u8>, limit: usize,
    ) -> Result<(), Error> {
        if !self.source.settings.is_some_and(|settings| settings.displays(Settings::E_DEPRECATED)) {
            return Ok(());
        }
        if let Value::Bytes(bytes) = original {
            let text = bytes.as_bytes().split(|&byte| byte == 0).next().unwrap_or_default();
            self.deprecated(output, limit, &[b"Implicit conversion from float-string \"", text, b"\" to int loses precision"])
        } else {
            let text = FloatText::shortest(number)?;
            self.deprecated(output, limit, &[b"Implicit conversion from float ", text.bytes(), b" to int loses precision"])
        }
    }

    pub(super) fn string_update_deprecation(
        self, output: &mut Vec<u8>, limit: usize, message: &[u8],
    ) -> Result<(), Error> {
        if self.source.settings.is_some_and(|settings| settings.displays(Settings::E_DEPRECATED)) {
            self.deprecated(output, limit, &[message])?;
        }
        Ok(())
    }

    #[cold]
    pub(super) fn automatic_array_conversion(
        self, output: &mut Vec<u8>, limit: usize,
    ) -> Result<(), Error> {
        self.deprecated(output, limit, &[b"Automatic conversion of false to array is deprecated"])
    }

    fn deprecated(self, output: &mut Vec<u8>, limit: usize, message: &[&[u8]]) -> Result<(), Error> {
        self.render(output, limit, b"\nDeprecated: ", message)
    }

    fn render(self, output: &mut Vec<u8>, limit: usize, heading: &[u8], message: &[&[u8]]) -> Result<(), Error> {
        let line = trace::site(self.source.layout, self.body, self.pc)
            .ok_or(Error::InvalidProgram)?.line;
        render_at(output, limit, self.source.file, line, heading, message)
    }
}

pub(super) fn render_at(output: &mut Vec<u8>, limit: usize, file: &[u8], line: u32, heading: &[u8], message: &[&[u8]]) -> Result<(), Error> {
    let mut buf = [0; 20];
    let prefix: &[&[u8]] = &[heading];
    let suffix: &[&[u8]] = &[b" in ", file, b" on line ", integer_bytes(i64::from(line), &mut buf), b"\n"];
    let fragments = || prefix.iter().chain(message).chain(suffix);
    let bytes = fragments().try_fold(0usize, |len, part| len.checked_add(part.len()).ok_or(Error::ResourceLimit))?;
    crate::memory::reserve(output, bytes, limit)?;
    for part in fragments() { output.extend_from_slice(part); }
    Ok(())
}

// A suppressed operand may enter another function, whose local catch must
// not undo suppression in the calling frame. Only restore an unchanged
// fatal-only mask. A user call to error_reporting() may have replaced it.
#[derive(Default)]
pub(super) struct Suppression(Vec<(usize, Option<i32>)>);
impl Suppression {
    const FATAL: i32 = 1 | 4 | 16 | 64 | 256 | 4096;

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn enter<'a>(
        &mut self,
        depth: usize,
        source: Option<super::trace::Source<'a>>,
        current: &mut Option<super::trace::Source<'a>>,
        warnings: &mut bool,
        limit: usize,
    ) -> Result<(), Error> {
        let old = current.and_then(|s| s.settings).map(|s| s.error_reporting);
        crate::memory::reserve(&mut self.0, 1, limit)?;
        self.0.push((depth, old));
        let context = current.get_or_insert(source.ok_or(Error::InvalidProgram)?);
        context
            .settings
            .get_or_insert(crate::ini::Settings::displayed())
            .error_reporting &= Self::FATAL;
        *warnings = false;
        Ok(())
    }

    pub fn leave(
        &mut self,
        depth: usize,
        current: &mut Option<super::trace::Source<'_>>,
        warnings: &mut bool,
    ) -> Result<(), Error> {
        let (frame, old) = self.0.pop().ok_or(Error::InvalidProgram)?;
        if frame != depth {
            return Err(Error::InvalidProgram);
        }
        let settings = current
            .as_mut()
            .and_then(|s| s.settings.as_mut())
            .ok_or(Error::InvalidProgram)?;
        if settings.error_reporting & !Self::FATAL == 0 {
            if let Some(mask) = old {
                settings.error_reporting = mask
            } else {
                *current = None;
                *warnings = false;
                return Ok(());
            }
        }
        *warnings = settings.displays(crate::ini::Settings::E_WARNING);
        Ok(())
    }

    pub fn unwind(
        &mut self,
        depth: usize,
        current: &mut Option<super::trace::Source<'_>>,
        warnings: &mut bool,
    ) -> Result<(), Error> {
        while let Some(&(frame, _)) = self.0.last() {
            if frame < depth {
                break;
            }
            self.leave(frame, current, warnings)?;
        }
        Ok(())
    }
}
