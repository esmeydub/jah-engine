//! JSON output for unit values, including property access and enum backing values.
use super::*;
use crate::ReferenceId;

const HEX_TAG: i64 = 1;
const HEX_AMP: i64 = 2;
const HEX_APOS: i64 = 4;
const HEX_QUOT: i64 = 8;
const FORCE_OBJECT: i64 = 16;
const PRETTY: i64 = 128;
const UNSLASHED: i64 = 64;
const UNICODE: i64 = 256;
const PARTIAL: i64 = 512;
const PRESERVE_ZERO: i64 = 1024;
pub(super) const THROW: i64 = 4_194_304;

pub(super) fn option(name: &str) -> Option<i64> {
    Some(match name {
        "JSON_HEX_TAG" => HEX_TAG,
        "JSON_HEX_AMP" => HEX_AMP,
        "JSON_HEX_APOS" => HEX_APOS,
        "JSON_HEX_QUOT" => HEX_QUOT,
        "JSON_FORCE_OBJECT" => FORCE_OBJECT,
        "JSON_PRETTY_PRINT" => PRETTY,
        "JSON_UNESCAPED_SLASHES" => UNSLASHED,
        "JSON_UNESCAPED_UNICODE" => UNICODE,
        "JSON_PARTIAL_OUTPUT_ON_ERROR" => PARTIAL,
        "JSON_PRESERVE_ZERO_FRACTION" => PRESERVE_ZERO,
        "JSON_THROW_ON_ERROR" => THROW,
        "JSON_OBJECT_AS_ARRAY" => 1,
        "JSON_BIGINT_AS_STRING" => 2,
        "JSON_INVALID_UTF8_IGNORE" => 1_048_576,
        "JSON_INVALID_UTF8_SUBSTITUTE" => 2_097_152,
        "JSON_ERROR_NONE" => 0,
        "JSON_ERROR_DEPTH" => 1,
        "JSON_ERROR_UTF8" => 5,
        "JSON_ERROR_RECURSION" => 6,
        "JSON_ERROR_INF_OR_NAN" => 7,
        "JSON_ERROR_UNSUPPORTED_TYPE" => 8,
        "JSON_ERROR_NON_BACKED_ENUM" => 11,
        _ => return None,
    })
}

#[derive(Clone, Copy)]
pub(super) enum Failure {
    Depth,
    Control,
    Syntax,
    PropertyName,
    Utf16,
    Utf8,
    Recursion,
    Nonfinite,
    NonBacked,
    Limit,
}

impl Failure {
    pub(super) fn code(self) -> i64 {
        match self {
            Self::Depth => 1,
            Self::Control => 3,
            Self::Syntax => 4,
            Self::PropertyName => 9,
            Self::Utf16 => 10,
            Self::Utf8 => 5,
            Self::Recursion => 6,
            Self::Nonfinite => 7,
            Self::Limit => 8,
            Self::NonBacked => 11,
        }
    }
    pub(super) fn message(self) -> &'static str {
        match self {
            Self::Depth => "Maximum stack depth exceeded",
            Self::Control => "Control character error, possibly incorrectly encoded",
            Self::Syntax => "Syntax error",
            Self::PropertyName => "The decoded property name is invalid",
            Self::Utf16 => "Single unpaired UTF-16 surrogate in unicode escape",
            Self::Utf8 => "Malformed UTF-8 characters, possibly incorrectly encoded",
            Self::Recursion => "Recursion detected",
            Self::Nonfinite => "Inf and NaN cannot be JSON encoded",
            Self::NonBacked => "Non-backed enums have no default serialization",
            Self::Limit => "Type is not supported",
        }
    }
}

struct Encoder {
    flags: i64,
    depth: usize,
    error: Option<Failure>,
    output: Vec<u8>,
    objects: HashSet<ObjectId>,
    references: HashSet<ReferenceId>,
}

impl Encoder {
    fn write(&mut self, bytes: &[u8]) -> R<()> {
        crate::memory::reserve(&mut self.output, bytes.len(), OUTPUT_LIMIT)
            .map_err(|_| "JSON output limit")?;
        self.output.extend_from_slice(bytes);
        Ok(())
    }

    fn pretty(&mut self, depth: usize) -> R<()> {
        if self.flags & PRETTY != 0 {
            self.write(b"\n")?;
            for _ in 0..depth {
                self.write(b"    ")?;
            }
        }
        Ok(())
    }

    fn string(&mut self, raw: &[u8]) -> R<()> {
        let Ok(value) = std::str::from_utf8(raw) else {
            return self.fail(Failure::Utf8, b"null");
        };
        self.write(b"\"")?;
        for ch in value.chars() {
            match ch {
                '"' if self.flags & HEX_QUOT != 0 => self.write(b"\\u0022")?,
                '"' => self.write(b"\\\"")?,
                '\\' => self.write(b"\\\\")?,
                '/' if self.flags & UNSLASHED == 0 => self.write(b"\\/")?,
                '\n' => self.write(b"\\n")?,
                '\r' => self.write(b"\\r")?,
                '\t' => self.write(b"\\t")?,
                '\u{8}' => self.write(b"\\b")?,
                '\u{c}' => self.write(b"\\f")?,
                '<' | '>' if self.flags & HEX_TAG != 0 => {
                    self.write(format!("\\u{:04x}", ch as u32).as_bytes())?
                }
                '&' if self.flags & HEX_AMP != 0 => self.write(b"\\u0026")?,
                '\'' if self.flags & HEX_APOS != 0 => self.write(b"\\u0027")?,
                _ if (ch as u32) < 32
                    || ch == '\u{2028}'
                    || ch == '\u{2029}'
                    || (!ch.is_ascii() && self.flags & UNICODE == 0) =>
                {
                    let mut buffer = [0; 2];
                    for code in ch.encode_utf16(&mut buffer) {
                        self.write(format!("\\u{code:04x}").as_bytes())?;
                    }
                }
                _ => self.write(ch.encode_utf8(&mut [0; 4]).as_bytes())?,
            }
        }
        self.write(b"\"")
    }

    fn fail(&mut self, error: Failure, replacement: &[u8]) -> R<()> {
        self.error = Some(error);
        self.write(replacement)
    }

    fn value(&mut self, req: &mut Request, value: &V, depth: usize) -> R<()> {
        if depth >= self.depth {
            return self.fail(Failure::Depth, b"null");
        }
        req.work = req.work.checked_sub(1).ok_or("JSON work limit")?;
        match value {
            V::Reference(id) => {
                if !self.references.insert(*id) {
                    return self.fail(Failure::Recursion, b"null");
                }
                let copy = req
                    .heap
                    .dereference(value)
                    .map_err(|_| "JSON reference")?
                    .share();
                let result = self.value(req, &copy, depth);
                self.references.remove(id);
                result
            }
            V::Null | V::Undefined => self.write(b"null"),
            V::Bool(value) => self.write(if *value { b"true" } else { b"false" }),
            V::Int(value) => self.write(value.to_string().as_bytes()),
            V::Float(value) if !value.is_finite() => self.fail(Failure::Nonfinite, b"0"),
            V::Float(value) => {
                let number = value.to_string();
                self.write(number.as_bytes())?;
                if self.flags & PRESERVE_ZERO != 0 && !number.contains(['.', 'e', 'E']) {
                    self.write(b".0")?;
                }
                Ok(())
            }
            V::Bytes(value) => self.string(value.as_bytes()),
            V::Object(id) if req.streams.contains_key(id) => self.fail(Failure::Limit, b"null"),
            V::Object(id) => self.object(req, *id, depth),
            V::Array(array) => self.array(req, array, depth, false),
        }
    }

    fn array(&mut self, req: &mut Request, array: &PhpArray, depth: usize, force: bool) -> R<()> {
        let object = force
            || self.flags & FORCE_OBJECT != 0
            || (0..array.len()).any(|i| {
                array
                    .entry(i)
                    .is_none_or(|(key, _)| key.as_int() != Some(i as i64))
            });
        self.write(if object { b"{" } else { b"[" })?;
        for i in 0..array.len() {
            if i > 0 {
                self.write(b",")?;
            }
            self.pretty(depth + 1)?;
            let (key, value) = array.entry(i).ok_or("JSON array entry")?;
            if object {
                if let Some(integer) = key.as_int() {
                    self.string(integer.to_string().as_bytes())?;
                } else {
                    self.string(key.as_bytes().ok_or("JSON array key")?)?;
                }
                self.write(if self.flags & PRETTY != 0 {
                    b": "
                } else {
                    b":"
                })?;
            }
            self.value(req, value, depth + 1)?;
        }
        if !array.is_empty() {
            self.pretty(depth)?;
        }
        self.write(if object { b"}" } else { b"]" })
    }

    fn object(&mut self, req: &mut Request, id: ObjectId, depth: usize) -> R<()> {
        if !self.objects.insert(id) {
            return self.fail(Failure::Recursion, b"null");
        }
        let result = (|| {
            let class = req.object_class(&V::Object(id))?;
            if req.is_a(&class, "JsonSerializable") {
                let result = req.dispatch(&Frame::default(), &V::Object(id), "jsonSerialize", vec![])?;
                if !matches!(result, V::Object(object) if object == id) {
                    return self.value(req, &result, depth);
                }
            }
            if req.is_a(&class, "UnitEnum") {
                let value = req
                    .heap
                    .property(id, b"value")
                    .map_err(|_| "enum JSON backing value")?
                    .map(V::share);
                return if let Some(value) = value {
                    self.value(req, &value, depth)
                } else {
                    self.fail(Failure::NonBacked, b"0")
                };
            }
            let properties = req.mangled_object_vars(&Frame::default(), id, false)?;
            let V::Array(mut array) = properties else {
                return Err("JSON object properties".into());
            };
            req.json_read_hooks(id, &mut array)?;
            self.array(req, &array, depth, true)
        })();
        self.objects.remove(&id);
        result
    }
}

impl Request {
    pub(super) fn json_encode(&mut self, args: &[V]) -> R<V> {
        let value = args.first().ok_or("JSON value")?;
        let flags = match args.get(1) {
            None => 0,
            Some(V::Int(value)) => *value,
            _ => return Err("JSON flags must be int".into()),
        };
        let depth = match args.get(2) {
            None => 512,
            Some(V::Int(value)) if *value > 0 && *value <= i32::MAX as i64 => *value as usize,
            _ => {
                return self.native_exception(
                    "ValueError",
                    "json_encode(): Argument #3 ($depth) must be greater than 0".into(),
                )
            }
        };
        let mut encoder = Encoder {
            flags,
            depth: depth.min(64),
            error: None,
            output: Vec::new(),
            objects: HashSet::new(),
            references: HashSet::new(),
        };
        encoder.value(self, value, 0)?;
        if let Some(error) = encoder.error {
            if flags & PARTIAL == 0 {
                if flags & THROW != 0 {
                    return self.native_exception("JsonException", error.message().into());
                }
                self.json_error = Some(error);
                return Ok(V::Bool(false));
            }
        }
        if flags & THROW == 0 || flags & PARTIAL != 0 {
            self.json_error = encoder.error;
        }
        Ok(V::Bytes(
            ByteString::from_bytes(&encoder.output, OUTPUT_LIMIT)
                .map_err(|_| "JSON output limit")?,
        ))
    }

    pub(super) fn json_last_error(&self, message: bool) -> R<V> {
        if message {
            text(self.json_error.map_or("No error", Failure::message))
        } else {
            Ok(V::Int(self.json_error.map_or(0, Failure::code)))
        }
    }
}
