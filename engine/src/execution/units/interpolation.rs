//! PHP string interpolation in execution units, including simple offsets.
use super::*;
use crate::compiler::units::double;

impl Request {
    pub(super) fn interpolate(&mut self, frame: &mut Frame, source: &str) -> R<V> {
        let raw = source.as_bytes();
        if !raw.windows(2).any(|pair| pair[0] == b'$' && identifier_start(pair[1])) {
            return double(source);
        }
        let mut index = 0;
        let mut literal = 0;
        let mut out = ByteString::with_capacity(raw.len().min(OUTPUT_LIMIT), OUTPUT_LIMIT).map_err(|_| "interpolation size")?;
        while index < raw.len() {
            if raw[index] == b'\\' {
                index += 2;
                continue;
            }
            let braced = raw[index..].starts_with(b"{$");
            let simple = raw[index] == b'$' && raw.get(index + 1).copied().is_some_and(identifier_start);
            if !braced && !simple {
                index += 1;
                continue;
            }
            append_bytes(&mut out, double(&source[literal..index])?)?;
            let value = if braced {
                let end = matching_brace(raw, index).ok_or("interpolation")?;
                let expression = format!("<?php {}", &source[index + 1..end]);
                index = end + 1;
                self.eval(frame, &scan(expression.as_bytes())?)?
            } else {
                self.simple_interpolation(frame, source, &mut index)?
            };
            let value = match value {
                V::Object(_) | V::Array(_) => self.cast_value(frame, "string", value)?,
                V::Bytes(_) => value,
                value => V::Bytes(super::super::scalar_cast::scalar_text(&value, OUTPUT_LIMIT, self.settings.precision())
                    .map_err(|error| format!("interpolated scalar {error:?}"))?),
            };
            append_bytes(&mut out, value)?;
            literal = index;
        }
        append_bytes(&mut out, double(&source[literal..])?)?;
        Ok(V::Bytes(out))
    }

    fn simple_interpolation(
        &mut self,
        frame: &mut Frame,
        source: &str,
        end: &mut usize,
    ) -> R<V> {
        let raw = source.as_bytes();
        let start = *end;
        *end = identifier_end(raw, start + 1);
        if raw.get(*end) == Some(&b'[') {
            let value = self.read_variable(frame, &source[start..*end])?;
            let index = *end + 1;
            let Some(close) = raw[index..].iter().position(|&b| b == b']').map(|n| n + index) else {
                return Err("unclosed interpolation offset".into());
            };
            let spelling = &source[index..close];
            let key = if spelling.starts_with('$') && index + 1 < close
                && identifier_start(raw[index + 1]) && identifier_end(raw, index + 1) == close
            {
                self.read_variable(frame, spelling)?
            } else if let Ok(number) = spelling.parse::<i64>() {
                V::Int(number)
            } else if index < close && identifier_start(raw[index]) && identifier_end(raw, index) == close {
                text(spelling)?
            } else {
                return Err("unsupported interpolation offset".into());
            };
            *end = close + 1;
            return self.interpolation_offset(frame, &value, &key);
        }
        let property_operator = if raw[*end..].starts_with(b"->") {
            2
        } else if raw[*end..].starts_with(b"?->") {
            3
        } else {
            0
        };
        if property_operator != 0 && raw.get(*end + property_operator).copied().is_some_and(identifier_start) {
            let property = *end + property_operator;
            *end = identifier_end(raw, property);
            let expression = format!("<?php {}", &source[start..*end]);
            return self.eval(frame, &scan(expression.as_bytes())?);
        }
        self.read_variable(frame, &source[start..*end])
    }
}

fn append_bytes(out: &mut ByteString, value: V) -> R<()> {
    let V::Bytes(value) = value else {
        return Err("non-string interpolation value".into());
    };
    out.append(value.as_bytes()).map_err(|_| "interpolation size".into())
}

fn identifier_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte >= 0x80
}

fn identifier_end(raw: &[u8], mut index: usize) -> usize {
    while raw.get(index).is_some_and(|&byte| identifier_start(byte) || byte.is_ascii_digit()) {
        index += 1;
    }
    index
}

fn matching_brace(raw: &[u8], mut index: usize) -> Option<usize> {
    let mut nesting = 0;
    let mut quote = None;
    while let Some(&byte) = raw.get(index) {
        if let Some(delimiter) = quote {
            if byte == b'\\' {
                index += 2;
                continue;
            }
            if byte == delimiter {
                quote = None;
            }
        } else {
            match byte {
                b'\'' | b'"' => quote = Some(byte),
                b'{' => nesting += 1,
                b'}' => {
                    nesting -= 1;
                    if nesting == 0 {
                        return Some(index);
                    }
                }
                _ => {}
            }
        }
        index += 1;
    }
    None
}
