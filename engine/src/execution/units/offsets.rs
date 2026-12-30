//! Normalize array keys and string offsets according to their distinct PHP rules.
use super::super::numeric_string::{classify, NumericString};
use super::*;

impl Request {
    pub(super) fn array_key(&mut self, frame: &Frame, value: &V) -> R<Key> {
        if let Some((number, _)) = self.resource(value) {
            self.unit_warning(
                frame,
                None,
                &format!("Resource ID#{number} used as offset, casting to integer ({number})"),
            )?;
            return Ok(Key::int(number));
        }
        if let V::Float(value) = value {
            let integer = super::super::integer_coercion::native_integer(*value);
            if integer as f64 != *value {
                self.unit_deprecation(
                    frame,
                    &format!("Implicit conversion from float {value} to int loses precision"),
                )?;
            }
            return Ok(Key::int(integer));
        }
        key(value)
    }

    pub(super) fn write_string_dimension(
        &mut self, frame: &mut Frame, mut bytes: ByteString, dimensions: &Tokens, rhs: V,
    ) -> R<(Option<ByteString>, V)> {
        if matches!(rhs, V::Reference(_)) {
            return self.raise_error("Cannot create references to/from string offsets".into());
        }
        let [dimension] = dimensions else {
            return self.raise_error("Cannot use string offset as an array".into());
        };
        if dimension.body().is_empty() {
            return self.raise_error("[] operator not supported for strings".into());
        }
        let key = self.eval(frame, dimension.body())?;
        if matches!(rhs, V::Undefined) {
            return self.raise_error("Cannot unset string offsets".into());
        }
        let index = self.string_offset_index(frame, &key, false)?.ok_or("string offset")?;
        if super::super::string_offset::before_start(&bytes, index) {
            self.unit_warning(frame, None, &format!("Illegal string offset {index}"))?;
            return Ok((None, V::Null));
        }
        let value = self.cast_value(frame, "string", rhs)?;
        let V::Bytes(value) = value else { return Err("string offset conversion".into()) };
        let Some(first) = value.as_bytes().first() else {
            return self.raise_error("Cannot assign an empty string to a string offset".into());
        };
        let first = V::Bytes(ByteString::from_bytes(&[*first], OUTPUT_LIMIT).map_err(|_| "string offset value")?);
        if value.len() > 1 {
            self.unit_warning(frame, None, "Only the first byte will be assigned to the string offset")?;
        }
        super::super::string_offset::write(&mut bytes, &V::Int(index), &first, OUTPUT_LIMIT, &mut self.work)
            .map_err(|error| format!("string offset assignment {error:?}"))?;
        Ok((Some(bytes), first))
    }

    pub(super) fn string_offset_index(
        &mut self,
        frame: &Frame,
        key: &V,
        quiet: bool,
    ) -> R<Option<i64>> {
        if let V::Int(index) = key {
            return Ok(Some(*index));
        }
        if let V::Bytes(key) = key {
            let raw = key.as_bytes();
            if let Some(NumericString::Int(index)) = classify(raw) {
                return Ok(Some(index));
            }
            if !quiet && classify(raw).is_none() {
                if let Some(index) = integer_prefix(raw) {
                    let display = String::from_utf8_lossy(raw);
                    self.unit_warning(
                        frame,
                        None,
                        &format!("Illegal string offset \"{display}\""),
                    )?;
                    return Ok(Some(index));
                }
            }
        }
        if quiet {
            return Ok(match key {
                V::Null | V::Undefined => Some(0),
                V::Bool(value) => Some(i64::from(*value)),
                V::Float(value) => {
                    let position = super::super::integer_coercion::native_integer(*value);
                    if position as f64 != *value {
                        let label = string(key)?;
                        self.unit_deprecation(frame, &format!(
                            "Implicit conversion from float {label} to int loses precision",
                        ))?;
                    }
                    Some(position)
                }
                _ => None,
            });
        }
        match key {
            V::Null | V::Undefined | V::Bool(_) | V::Float(_) => {
                self.unit_warning(frame, None, "String offset cast occurred")?;
                let integer = match key {
                    V::Float(number) => super::super::integer_coercion::native_integer(*number),
                    V::Bool(value) => i64::from(*value),
                    _ => 0,
                };
                Ok(Some(integer))
            }
            _ => {
                let actual = self.value_type(key)?;
                self.native_exception(
                    "TypeError",
                    format!("Cannot access offset of type {actual} on string"),
                )
            }
        }
    }
}

fn integer_prefix(mut input: &[u8]) -> Option<i64> {
    while input.first().is_some_and(u8::is_ascii_whitespace) {
        input = &input[1..];
    }
    let sign = usize::from(
        input
            .first()
            .is_some_and(|byte| matches!(byte, b'+' | b'-')),
    );
    let digits = input
        .get(sign..)?
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    if digits == 0
        || input
            .get(sign + digits)
            .is_some_and(|byte| matches!(byte, b'.' | b'e' | b'E'))
    {
        return None;
    }
    std::str::from_utf8(input.get(..sign + digits)?)
        .ok()?
        .parse()
        .ok()
}
