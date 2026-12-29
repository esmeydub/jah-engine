//! Request random values sourced from the operating system on supported hosts.
use super::*;
use std::fs::File;
use std::io::Read;

const MAX_RANDOM: i64 = i32::MAX as i64;

impl Request {
    fn random_parameter(
        &mut self, frame: &Frame, name: &str, param: &str, index: usize, value: &V,
    ) -> R<i64> {
        if let V::Int(number) = value {
            return Ok(*number);
        }
        if !self.call_trace.scope_strict(&frame.ctx) {
            let converted = super::super::integer_coercion::parameter(value, OUTPUT_LIMIT)
                .ok().map(V::Int).or(self.convert_field_scalar(&["int"], value)?);
            if let Some(V::Int(number)) = converted {
                return Ok(number);
            }
        }
        let actual = self.call_diagnostic_type(value)?;
        self.native_exception("TypeError", format!(
            "{name}(): Argument #{} (${param}) must be of type int, {actual} given", index + 1
        ))
    }

    pub(super) fn random_native(&mut self, frame: &Frame, name: &str, args: &[V]) -> R<V> {
        let expected = match name {
            "random_bytes" => 1,
            "getrandmax" | "mt_getrandmax" => 0,
            _ => 2,
        };
        if name == "rand" && args.is_empty() {
            return self.random_range(0, MAX_RANDOM);
        }
        if args.len() != expected {
            return self.native_exception("ArgumentCountError", format!(
                "{name}() expects exactly {expected} argument{}, {} given",
                if expected == 1 { "" } else { "s" }, args.len()
            ));
        }
        if expected == 0 {
            return Ok(V::Int(MAX_RANDOM));
        }
        if name == "random_bytes" {
            let length = self.random_parameter(frame, name, "length", 0, &args[0])?;
            if length < 1 {
                return self.native_exception("ValueError", "random_bytes(): Argument #1 ($length) must be greater than 0".into());
            }
            let length = usize::try_from(length).map_err(|_| "random bytes limit")?;
            if length > DEFAULT_LIMITS.string_bytes { return Err("random bytes limit".into()); }
            let mut output = Vec::new();
            output.try_reserve_exact(length).map_err(|_| "random bytes reservation")?;
            output.resize(length, 0);
            let mut source = self.random_source()?;
            self.read_random(&mut source, &mut output)?;
            return Ok(V::Bytes(crate::ByteString::from_bytes(&output, DEFAULT_LIMITS.string_bytes)
                .map_err(|_| "random bytes result")?));
        }
        let lower = self.random_parameter(frame, name, "min", 0, &args[0])?;
        let upper = self.random_parameter(frame, name, "max", 1, &args[1])?;
        if lower > upper {
            if name == "rand" {
                return self.random_range(upper, lower);
            }
            return self.native_exception("ValueError", format!(
                "{name}(): Argument #1 ($min) must be less than or equal to argument #2 ($max)"
            ));
        }
        self.random_range(lower, upper)
    }

    fn random_source(&mut self) -> R<File> {
        File::open("/dev/urandom").or_else(|_| self.native_exception(
            "Random\\RandomException", "Failed to obtain operating system randomness".into(),
        ))
    }

    fn read_random(&mut self, source: &mut File, bytes: &mut [u8]) -> R<()> {
        source.read_exact(bytes).or_else(|_| self.native_exception(
            "Random\\RandomException", "Failed to read operating system randomness".into(),
        ))
    }

    fn random_range(&mut self, lower: i64, upper: i64) -> R<V> {
        let span = lower.abs_diff(upper).wrapping_add(1);
        if span == 1 { return Ok(V::Int(lower)); }
        let mut source = self.random_source()?;
        let mut bytes = [0; 8];
        let threshold = if span == 0 { 0 } else { span.wrapping_neg() % span };
        for _ in 0..128 {
            self.read_random(&mut source, &mut bytes)?;
            let sample = u64::from_ne_bytes(bytes);
            if span == 0 { return Ok(V::Int(sample as i64)); }
            if sample >= threshold {
                return Ok(V::Int(lower.wrapping_add((sample % span) as i64)));
            }
        }
        self.native_exception("Random\\RandomException", "Failed to generate an in-range random integer".into())
    }
}
