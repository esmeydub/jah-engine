//! Default PHP precision=14, locale-independent scalar float rendering.
//! Round once to 14 significant digits before choosing notation. Fixed stack
//! buffers: no intermediate String or heap allocation. Diagnostic dumps use
//! shortest round-trip digits (default serialize_precision=-1).
use super::Error;
use std::fmt::{self, Write};

pub(super) struct FloatText { buf: [u8; 32], len: usize }
impl FloatText {
    fn empty() -> Self { Self { buf: [0; 32], len: 0 } }
    pub(super) fn bytes(&self) -> &[u8] { &self.buf[..self.len] }
    fn put(&mut self, bytes: &[u8]) -> Result<(), Error> {
        let end = self.len.checked_add(bytes.len()).ok_or(Error::ResourceLimit)?;
        self.buf.get_mut(self.len..end).ok_or(Error::ResourceLimit)?.copy_from_slice(bytes);
        self.len = end;
        Ok(())
    }
    pub(super) fn new(n: f64) -> Result<Self, Error> { Self::render(n, 14) }
    pub(super) fn shortest(n: f64) -> Result<Self, Error> { Self::render(n, -1) }

    pub(super) fn render(n: f64, precision: i8) -> Result<Self, Error> {
        let mut out = Self::empty();
        if n.is_nan() { out.put(b"NAN")?; return Ok(out); }
        if n.is_sign_negative() { out.put(b"-")?; }
        if n.is_infinite() { out.put(b"INF")?; return Ok(out); }
        if n == 0.0 { out.put(b"0")?; return Ok(out); }
        let mut scratch = Self::empty();
        let significant = precision.max(1) as usize;
        if precision < 0 {
            write!(&mut scratch, "{:e}", n.abs())
        } else if precision == 14 {
            write!(&mut scratch, "{:.13e}", n.abs())
        } else {
            write!(&mut scratch, "{:.*e}", significant - 1, n.abs())
        }.map_err(|_| Error::ResourceLimit)?;
        let text = std::str::from_utf8(scratch.bytes()).map_err(|_| Error::InvalidProgram)?;
        let (mantissa, exponent) = text.split_once('e').ok_or(Error::InvalidProgram)?;
        let exponent: i32 = exponent.parse().map_err(|_| Error::InvalidProgram)?;
        let mut digits = [0u8; 17]; let mut len = 0;
        for b in mantissa.bytes() {
            if b == b'.' { continue; }
            if !b.is_ascii_digit() { return Err(Error::InvalidProgram); }
            *digits.get_mut(len).ok_or(Error::InvalidProgram)? = b;
            len += 1;
        }
        if len == 0 || !(-324..=308).contains(&exponent) { return Err(Error::InvalidProgram); }
        while len > 1 && digits[len-1] == b'0' { len -= 1; }
        let d = &digits[..len];
        let scientific_start = if precision < 0 { 17 } else { significant as i32 };
        if !(-4..scientific_start).contains(&exponent) {
            out.put(&d[..1])?; out.put(b".")?;
            if len == 1 { out.put(b"0")?; } else { out.put(&d[1..])?; }
            out.put(if exponent < 0 { b"E-" } else { b"E+" })?;
            write!(&mut out, "{}", exponent.unsigned_abs()).map_err(|_| Error::ResourceLimit)?;
        } else if exponent < 0 {
            out.put(b"0.")?;
            for _ in 0..(-exponent-1) { out.put(b"0")?; }
            out.put(d)?;
        } else {
            let point = exponent as usize + 1;
            if point >= len {
                out.put(d)?;
                for _ in len..point { out.put(b"0")?; }
            } else { out.put(&d[..point])?; out.put(b".")?; out.put(&d[point..])?; }
        }
        Ok(out)
    }
}
impl Write for FloatText {
    fn write_str(&mut self, s: &str) -> fmt::Result { self.put(s.as_bytes()).map_err(|_| fmt::Error) }
}
