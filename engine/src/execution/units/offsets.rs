//! Normalize array keys and string offsets according to their distinct PHP rules.
use super::super::numeric_string::{classify, NumericString};
use super::expr::Access;
use super::*;

pub(super) enum ReferenceOffset<'a> {
    Tokens(&'a Tokens),
    Value(Option<V>),
}

impl ReferenceOffset<'_> {
    fn is_append(&self) -> bool {
        match self {
            Self::Tokens(tokens) => tokens.is_empty(),
            Self::Value(value) => value.is_none(),
        }
    }

    fn evaluate(self, request: &mut Request, frame: &mut Frame) -> R<V> {
        match self {
            Self::Tokens(tokens) => request.eval(frame, tokens),
            Self::Value(value) => Ok(value.unwrap_or(V::Null)),
        }
    }
}

impl Request {
    pub(super) fn false_array_deprecation(&mut self, frame: &Frame) -> R<()> {
        self.unit_deprecation(frame, "Automatic conversion of false to array is deprecated")
    }

    pub(super) fn update_appended_value(
        &mut self, frame: &mut Frame, target: &Tokens, operator: &str, source: &Tokens,
    ) -> R<V> {
        let base = &target[..target.len() - 1];
        let computed = base.len() != 1 || !s(base, 0).starts_with('$');
        let receiver = if computed { Some(self.eval(frame, base)?) } else { None };
        // The append slot is allocated after evaluating the RHS, even if the
        // operation itself later fails.
        let rhs = self.eval(frame, source)?;
        let receiver = match receiver {
            Some(receiver) => receiver,
            None => self.reference_offset_base(frame, base)?,
        };
        if matches!(receiver, V::Bytes(_)) {
            return self.raise_error("[] operator not supported for strings".into());
        }
        let offset = target.last().ok_or("compound append offset")?.body();
        let overloaded = if matches!(receiver, V::Object(_)) {
            let class = self.object_class(&receiver)?;
            !class.eq_ignore_ascii_case("WeakMap") && self.is_a(&class, "ArrayAccess")
        } else {
            false
        };
        let (lhs, cell) = if overloaded {
            (self.dispatch(frame, &receiver, "offsetGet", vec![V::Null])?, None)
        } else {
            let V::Reference(cell) = self.bind_offset_reference(frame, base, offset, receiver.share())? else {
                return Err("compound append destination".into());
            };
            (self.dynamic_return(V::Reference(cell))?, Some(cell))
        };
        let value = if operator == ".=" {
            self.concat_values(frame, lhs, rhs)?
        } else {
            self.binary_value(frame, operator.trim_end_matches('='), &lhs, &rhs)?
        };
        if let Some(cell) = cell {
            self.assign_tracked_reference(cell, &value)?;
        } else {
            self.dispatch(frame, &receiver, "offsetSet", vec![V::Null, value.share()])?;
        }
        Ok(value)
    }

    pub(super) fn reference_offset_base(&mut self, frame: &mut Frame, base: &Tokens) -> R<V> {
        if base.len() == 1 && s(base, 0).starts_with('$') {
            let name = self.variable_name(frame, &base[0], true)?;
            self.read_variable_mode(frame, &name, Access::Coalesce)
        } else {
            self.eval(frame, base)
        }
    }

    pub(super) fn bind_offset_reference(
        &mut self, f: &mut Frame, base: &Tokens, offset: &Tokens, input: V,
    ) -> R<V> {
        let (replacement, reference) = self.materialize_offset_reference(f, ReferenceOffset::Tokens(offset), input)?;
        if let Some(value) = replacement {
            self.assign(f, base, value)?;
        }
        Ok(reference)
    }

    pub(super) fn materialize_offset_reference(
        &mut self, f: &mut Frame, offset: ReferenceOffset<'_>, input: V,
    ) -> R<(Option<V>, V)> {
        let mut a = match input {
            V::Array(a) => a,
            V::Null => self.array(),
            V::Bool(false) => {
                self.false_array_deprecation(f)?;
                self.array()
            }
            V::Bytes(_) => {
                if offset.is_append() {
                    return self.raise_error("[] operator not supported for strings".into());
                }
                let key = offset.evaluate(self, f)?;
                self.string_offset_index(f, &key, false)?;
                return self.raise_error("Cannot create references to/from string offsets".into());
            }
            V::Object(object) if self.object_class(&V::Object(object))?.eq_ignore_ascii_case("WeakMap") => {
                if offset.is_append() {
                    return self.raise_error("Cannot append to WeakMap".into());
                }
                let key = offset.evaluate(self, f)?;
                return self.bind_weak_map_value(object, key).map(|id| (None, V::Reference(id)));
            }
            obj @ V::Object(_) if self.is_a(&self.object_class(&obj)?, "ArrayAccess") => {
                let key = offset.evaluate(self, f)?;
                let value = self.dispatch(f, &obj, "offsetGet", vec![key])?;
                if !matches!(value, V::Object(_) | V::Reference(_)) {
                    return Err("non-addressable overloaded offset".into());
                }
                // A by-value offsetGet returning an object preserves its
                // identity. Rebinding the local cell cannot replace the offset.
                let id = self.heap.reference_for(&value).map_err(|_| "overloaded offset")?;
                return Ok((None, V::Reference(id)));
            }
            _ => return Err("expected reference array".into()),
        };
        if offset.is_append() {
            let id = self
                .heap
                .reference_for(&V::Null)
                .map_err(|_| "append reference")?;
            a.append(V::Reference(id))
                .map_err(|_| "array append reference")?;
            return Ok((Some(V::Array(a)), V::Reference(id)));
        }
        let key = key(&offset.evaluate(self, f)?)?;
        let id = self
            .heap
            .reference_for(a.get(&key).unwrap_or(&V::Null))
            .map_err(|_| "offset reference")?;
        a.set(key, V::Reference(id))
            .map_err(|_| "array reference")?;
        Ok((Some(V::Array(a)), V::Reference(id)))
    }

    pub(super) fn array_key(&mut self, frame: &Frame, value: &V) -> R<Key> {
        if let Some((number, _)) = self.resource(value) {
            self.unit_warning(
                frame,
                None,
                &format!("Resource ID#{number} used as offset, casting to integer ({number})"),
            )?;
            return Ok(Key::int(number));
        }
        if matches!(value, V::Array(_) | V::Object(_)) {
            let kind = self.value_type(value)?;
            return self.native_exception("TypeError", format!("Cannot access offset of type {kind} on array"));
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
        &mut self, frame: &mut Frame, bytes: ByteString, dimensions: &Tokens, rhs: V,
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
        self.write_string_offset(frame, bytes, &key, rhs)
    }

    pub(super) fn write_string_offset(
        &mut self, frame: &Frame, mut bytes: ByteString, key: &V, rhs: V,
    ) -> R<(Option<ByteString>, V)> {
        if matches!(rhs, V::Reference(_)) {
            return self.raise_error("Cannot create references to/from string offsets".into());
        }
        if matches!(rhs, V::Undefined) {
            return self.raise_error("Cannot unset string offsets".into());
        }
        let index = self.string_offset_index(frame, key, false)?.ok_or("string offset")?;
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
