//! A bounded JSON decoder producing request-local arrays and stdClass objects.
use super::json_values::{Failure, THROW};
use super::*;

const BIGINT_AS_STRING: i64 = 2;
const INVALID_UTF8_IGNORE: i64 = 1_048_576;
const INVALID_UTF8_SUBSTITUTE: i64 = 2_097_152;

enum DecodeError {
    Format(Failure),
    Engine(String),
}
impl From<Failure> for DecodeError {
    fn from(error: Failure) -> Self { Self::Format(error) }
}
impl From<String> for DecodeError {
    fn from(error: String) -> Self { Self::Engine(error) }
}
type Decode<T> = Result<T, DecodeError>;

impl Request {
    pub(super) fn json_decode(&mut self, frame: &Frame, args: &[V], line: Option<u32>) -> R<V> {
        if !(1..=4).contains(&args.len()) {
            return self.native_exception("ArgumentCountError", format!(
                "json_decode() expects {} arguments, {} given",
                if args.is_empty() { "at least 1" } else { "at most 4" }, args.len(),
            ));
        }
        let source = self.native_string_argument(frame, "json_decode", "json", &args[0], line)?;
        let depth = match args.get(2) {
            None => 512usize,
            Some(V::Int(value)) if (1..=i32::MAX as i64).contains(value) => *value as usize,
            _ => return self.native_exception("ValueError", "json_decode(): Argument #3 ($depth) must be greater than 0 and less than or equal to 2147483647".into()),
        };
        let flags = match args.get(3) {
            None => 0,
            Some(V::Int(flags)) => *flags,
            _ => return self.native_exception("TypeError", "json_decode(): Argument #4 ($flags) must be of type int".into()),
        };
        let as_array = match args.get(1) {
            None | Some(V::Null) => flags & 1 != 0,
            Some(value) => yes(value)?,
        };
        self.work = self.work.checked_sub(source.len()).ok_or("JSON decode work limit")?;
        let mut parser = Decoder { remaining: source.as_bytes(), as_array, depth: depth.min(64), flags };
        let result = parser.value(self, 0).and_then(|value| {
            parser.whitespace();
            if parser.remaining.is_empty() { Ok(value) } else { Err(Failure::Syntax.into()) }
        });
        match result {
            Ok(value) => {
                if flags & THROW == 0 {
                    self.json_error = None;
                }
                Ok(value)
            }
            Err(DecodeError::Engine(error)) => Err(error),
            Err(DecodeError::Format(error)) if flags & THROW != 0 => {
                let result: R<V> = self.native_exception("JsonException", error.message().into());
                if let Some(V::Object(id)) = self.thrown {
                    self.heap.set_property(id, &bytes("code")?, &V::Int(error.code())).map_err(|_| "JSON exception code")?;
                }
                result
            }
            Err(DecodeError::Format(error)) => {
                self.json_error = Some(error);
                Ok(V::Null)
            }
        }
    }
}

struct Decoder<'a> {
    remaining: &'a [u8],
    as_array: bool,
    depth: usize,
    flags: i64,
}

impl Decoder<'_> {
    fn whitespace(&mut self) {
        let size = self.remaining.iter().take_while(|&&byte| matches!(byte, b' ' | b'\n' | b'\r' | b'\t')).count();
        self.remaining = &self.remaining[size..];
    }

    fn take(&mut self, wanted: u8) -> bool {
        if self.remaining.first() != Some(&wanted) { return false; }
        self.remaining = &self.remaining[1..];
        true
    }

    fn value(&mut self, request: &mut Request, depth: usize) -> Decode<V> {
        self.whitespace();
        match self.remaining.first().copied() {
            Some(b'[' | b'{') if depth + 1 >= self.depth => Err(Failure::Depth.into()),
            Some(b'[') => self.array(request, depth + 1),
            Some(b'{') => self.object(request, depth + 1),
            Some(b'"') => Ok(V::Bytes(self.string()?)),
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ => {
                for (word, value) in [(b"null".as_slice(),V::Null),(b"true",V::Bool(true)),(b"false",V::Bool(false))] {
                    if let Some(tail) = self.remaining.strip_prefix(word) {
                        self.remaining = tail;
                        return Ok(value);
                    }
                }
                Err(Failure::Syntax.into())
            }
        }
    }

    fn array(&mut self, request: &mut Request, depth: usize) -> Decode<V> {
        self.take(b'[');
        self.whitespace();
        let mut output = request.array();
        if !self.take(b']') {
            loop {
                output.append(self.value(request, depth)?).map_err(|_| "JSON array capacity".to_owned())?;
                self.whitespace();
                if self.take(b']') { break; }
                if !self.take(b',') { return Err(Failure::Syntax.into()); }
            }
        }
        Ok(V::Array(output))
    }

    fn object(&mut self, request: &mut Request, depth: usize) -> Decode<V> {
        self.take(b'{');
        self.whitespace();
        let mut array = request.array();
        let object = if self.as_array { None } else { Some(request.reflect("stdClass", &[])?) };
        if !self.take(b'}') {
            loop {
                self.whitespace();
                let name = self.string()?;
                self.whitespace();
                if !self.take(b':') { return Err(Failure::Syntax.into()); }
                let value = self.value(request, depth)?;
                if let Some(id) = object {
                    if name.as_bytes().first() == Some(&0) { return Err(Failure::PropertyName.into()); }
                    request.heap.set_property(id, &name, &value).map_err(|_| "JSON object capacity".to_owned())?;
                } else {
                    array.set(Key::bytes(name.as_bytes()), value).map_err(|_| "JSON object array capacity".to_owned())?;
                }
                self.whitespace();
                if self.take(b'}') { break; }
                if !self.take(b',') { return Err(Failure::Syntax.into()); }
            }
        }
        Ok(object.map_or(V::Array(array), V::Object))
    }

    fn string(&mut self) -> Decode<ByteString> {
        if !self.take(b'"') { return Err(Failure::Syntax.into()); }
        let mut result = Vec::new();
        loop {
            let stop = self.remaining.iter().position(|&byte| matches!(byte,b'"'|b'\\'|0..=31)).ok_or(Failure::Syntax)?;
            self.text(&mut result, &self.remaining[..stop])?;
            self.remaining = &self.remaining[stop..];
            if self.take(b'"') { break; }
            if !self.take(b'\\') { return Err(Failure::Control.into()); }
            let (escape, tail) = self.remaining.split_first().ok_or(Failure::Syntax)?;
            self.remaining = tail;
            let byte = match escape {
                b'"' | b'\\' | b'/' => *escape,
                b'b' => 8,
                b'f' => 12,
                b'n' => b'\n',
                b'r' => b'\r',
                b't' => b'\t',
                b'u' => {
                    let high = self.hex()?;
                    let code = if (0xd800..=0xdbff).contains(&high) {
                        self.remaining = self.remaining.strip_prefix(b"\\u").ok_or(Failure::Utf16)?;
                        let low = self.hex()?;
                        if !(0xdc00..=0xdfff).contains(&low) { return Err(Failure::Utf16.into()); }
                        0x10000 + ((high - 0xd800) << 10) + low - 0xdc00
                    } else { high };
                    let character = char::from_u32(code).ok_or(Failure::Utf16)?;
                    append(&mut result, character.encode_utf8(&mut [0; 4]).as_bytes())?;
                    continue;
                }
                _ => return Err(Failure::Syntax.into()),
            };
            append(&mut result, &[byte])?;
        }
        ByteString::from_bytes(&result, OUTPUT_LIMIT).map_err(|_| DecodeError::Engine("JSON string capacity".into()))
    }

    fn text(&self, into: &mut Vec<u8>, mut input: &[u8]) -> Decode<()> {
        while let Err(error) = std::str::from_utf8(input) {
            if self.flags & (INVALID_UTF8_IGNORE | INVALID_UTF8_SUBSTITUTE) == 0 {
                return Err(Failure::Utf8.into());
            }
            append(into, &input[..error.valid_up_to()])?;
            if self.flags & INVALID_UTF8_SUBSTITUTE != 0 {
                append(into, "\u{fffd}".as_bytes())?;
            }
            input = input.get(error.valid_up_to() + error.error_len().unwrap_or(input.len() - error.valid_up_to())..)
                .ok_or(Failure::Utf8)?;
        }
        append(into, input)
    }

    fn hex(&mut self) -> Decode<u32> {
        let (source, remaining) = self.remaining.split_at_checked(4).ok_or(Failure::Syntax)?;
        self.remaining = remaining;
        let mut value = 0;
        for byte in source {
            value = value * 16 + char::from(*byte).to_digit(16).ok_or(Failure::Syntax)?;
        }
        Ok(value)
    }

    fn number(&mut self) -> Decode<V> {
        let original = self.remaining;
        self.take(b'-');
        let digits = if self.take(b'0') { 1 } else { self.digits() };
        if digits == 0 { return Err(Failure::Syntax.into()); }
        let decimal = self.take(b'.');
        if decimal && self.digits() == 0 { return Err(Failure::Syntax.into()); }
        let exponent = self.take(b'e') || self.take(b'E');
        if exponent {
            if !self.take(b'+') { self.take(b'-'); }
            if self.digits() == 0 { return Err(Failure::Syntax.into()); }
        }
        let token = &original[..original.len() - self.remaining.len()];
        let text = std::str::from_utf8(token).map_err(|_| Failure::Syntax)?;
        if !decimal && !exponent {
            if let Ok(value) = text.parse::<i64>() { return Ok(V::Int(value)); }
            if self.flags & BIGINT_AS_STRING != 0 {
                return super::text(text).map_err(DecodeError::Engine);
            }
        }
        text.parse::<f64>().map(V::Float).map_err(|_| Failure::Syntax.into())
    }

    fn digits(&mut self) -> usize {
        let count = self.remaining.iter().take_while(|byte| byte.is_ascii_digit()).count();
        self.remaining = &self.remaining[count..];
        count
    }
}

fn append(output: &mut Vec<u8>, bytes: &[u8]) -> Decode<()> {
    crate::memory::reserve(output, bytes.len(), OUTPUT_LIMIT).map_err(|_| "JSON string capacity".to_owned())?;
    output.extend_from_slice(bytes);
    Ok(())
}
