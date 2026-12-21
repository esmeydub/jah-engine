//! Static PHP string literals, decoded into bounded binary strings.
use super::{err, CompileError};
use crate::ByteString;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LiteralKind { Single, Double, Heredoc, Nowdoc }

// Borrow both literal and interpolation source. Unsupported extended syntax
// must not silently become literal bytes.
pub(super) fn scan<'a>(s: &'a [u8], i: &mut usize, pos: usize) -> Result<(&'a [u8], bool, bool), CompileError> {
    let quote = s[*i];
    let double = quote == b'"';
    *i += 1;
    let start = *i;
    let mut interpolated = false;
    loop {
        match s.get(*i).copied() {
            Some(b) if b == quote => {
                let raw = &s[start..*i];
                *i += 1;
                return Ok((raw, double, interpolated));
            }
            Some(b'\\') => {
                *i += 1;
                if *i >= s.len() { return Err(err(pos, "unterminated string")); }
                *i += 1;
            }
            Some(b'$' | b'{') if double => {
                if let Some((end, _)) = variable_at(s, *i, 0)? {
                    interpolated = true;
                    *i = end;
                } else {
                    *i += 1;
                }
            }
            Some(_) => *i += 1,
            None => return Err(err(pos, "unterminated string")),
        }
    }
}

pub(super) struct Interpolation<'a> {
    pub(super) name: &'a [u8],
    pub(super) access: Access<'a>,
}
pub(super) enum Access<'a> {
    Value,
    Offset(&'a [u8]),
    Property(&'a [u8]),
}

// Unbraced interpolation uses the spelling of a literal offset, rather
// than evaluating it as a PHP number. The ordinary array-key conversion
// later decides which decimal spellings denote integer keys.
fn literal_offset(source: &[u8]) -> Option<(&[u8], usize)> {
    let end = if source.first().is_some_and(|&b| super::ident(b)) {
        source.iter().take_while(|&&b| super::ident_more(b)).count()
    } else {
        let sign = usize::from(source.first() == Some(&b'-'));
        let digits = &source[sign..];
        if digits.starts_with(b"0x") || digits.starts_with(b"0X") {
            let count = digits[2..].iter().take_while(|b| b.is_ascii_hexdigit()).count();
            if count == 0 { return None; }
            sign + 2 + count
        } else {
            let count = digits.iter().take_while(|b| b.is_ascii_digit()).count();
            if count == 0 { return None; }
            sign + count
        }
    };
    (source.get(end) == Some(&b']')).then(|| (&source[..end], end + 1))
}

fn variable_at(source: &[u8], at: usize, origin: usize) -> Result<Option<(usize, Interpolation<'_>)>, CompileError> {
    let braced = source[at..].starts_with(b"{$");
    if !braced && source[at] != b'$' { return Ok(None); }
    let start = at + if braced { 2 } else { 1 };
    let invalid = || err(origin + at, "string interpolation unsupported");
    let first = source.get(start).copied();
    if !first.is_some_and(super::ident) {
        if braced || first.is_some_and(|b| b == b'{' || b >= 0x80) {
            return Err(invalid());
        }
        return Ok(None);
    }
    let mut end = start + 1;
    while source.get(end).is_some_and(|&b| super::ident_more(b)) { end += 1; }
    let tail = &source[end..];
    let name = &source[start..end];
    if super::special_variable(name) {
        return Err(err(origin + at, "special variable unsupported"));
    }
    if braced {
        if let Some(body) = tail.strip_prefix(b"->") {
            let width = body.iter().take_while(|&&b| super::ident_more(b)).count();
            if width == 0 || !super::ident(body[0]) || body.get(width) != Some(&b'}') {
                return Err(invalid());
            }
            return Ok(Some((end + 3 + width, Interpolation {
                name, access: Access::Property(&body[..width]),
            })));
        }
        if let Some(body) = tail.strip_prefix(b"[") {
            let quote = *body.first().filter(|&&b| matches!(b, b'\'' | b'"')).ok_or_else(invalid)?;
            let key = &body[1..];
            let len = key.iter().position(|&b| b == quote).ok_or_else(invalid)?;
            if !key[len+1..].starts_with(b"]}") || key[..len].contains(&b'\\')
                || quote == b'"' && key[..len].contains(&b'$') {
                return Err(invalid());
            }
            return Ok(Some((end + 5 + len, Interpolation {
                name, access: Access::Offset(&key[..len]),
            })));
        }
        if !tail.starts_with(b"}") { return Err(invalid()); }
        return Ok(Some((end + 1, Interpolation { name, access: Access::Value })));
    }
    if let Some(body) = tail.strip_prefix(b"[") {
        match body.first() {
            Some(b'\'') => return Err(err(origin + end + 1, "quoted interpolation offset")),
            Some(b'"') => return Err(err(origin + end + 1, "double quoted interpolation offset")),
            _ => {}
        }
        let (offset, width) = literal_offset(body).ok_or_else(invalid)?;
        return Ok(Some((end + 1 + width, Interpolation { name, access: Access::Offset(offset) })));
    }
    let extended = [b"->".as_slice(), b"?->"].into_iter()
        .any(|op| tail.strip_prefix(op).and_then(|after| after.first())
            .is_some_and(|&b| super::ident(b) || b >= 0x80));
    if extended || tail.first().is_some_and(|&b| b >= 0x80) {
        return Err(invalid());
    }
    Ok(Some((end, Interpolation { name, access: Access::Value })))
}

/// Yields each literal fragment followed by its interpolated value, if any.
pub(super) fn next_fragment<'a>(
    raw: &'a [u8], cursor: &mut usize, origin: usize,
) -> Result<(&'a [u8], Option<Interpolation<'a>>), CompileError> {
    let start = *cursor;
    while *cursor < raw.len() {
        let at = *cursor;
        if raw[at] == b'\\' {
            *cursor += 2;
        } else if let Some((end, value)) = variable_at(raw, at, origin)? {
            *cursor = end;
            return Ok((&raw[start..at], Some(value)));
        } else {
            *cursor += 1;
        }
    }
    Ok((&raw[start..], None))
}

// Zend's Unicode escape encodes code points even in the surrogate range.
// PHP strings are bytes, not Rust str. All conversions fit their masks.
fn unicode_bytes(n: u32, out: &mut Vec<u8>) {
    if n <= 0x7f { out.push(n as u8); }
    else if n <= 0x7ff { out.extend_from_slice(&[(0xc0 | (n >> 6)) as u8, (0x80 | (n & 63)) as u8]); }
    else if n <= 0xffff { out.extend_from_slice(&[(0xe0 | (n >> 12)) as u8, (0x80 | ((n >> 6) & 63)) as u8, (0x80 | (n & 63)) as u8]); }
    else { out.extend_from_slice(&[(0xf0 | (n >> 18)) as u8, (0x80 | ((n >> 12) & 63)) as u8, (0x80 | ((n >> 6) & 63)) as u8, (0x80 | (n & 63)) as u8]); }
}

pub(super) fn decode(raw: &[u8], kind: LiteralKind, limit: usize, pos: usize) -> Result<ByteString, CompileError> {
    if kind == LiteralKind::Nowdoc {
        return ByteString::from_bytes(raw, limit).map_err(|_| err(pos, "string capacity"));
    }
    let mut out = Vec::new();
    // Every supported escape produces at most as many bytes as its source.
    out.try_reserve_exact(raw.len()).map_err(|_| err(pos, "string reservation"))?;
    let mut j = 0;
    while j < raw.len() {
        let b = raw[j];
        j += 1;
        if b != b'\\' { out.push(b); continue; }
        let Some(&next) = raw.get(j) else {
            if kind == LiteralKind::Heredoc { out.push(b); break; }
            return Err(err(pos, "unterminated escape"));
        };
        if kind == LiteralKind::Single {
            if matches!(next, b'\\' | b'\'') { out.push(next); j += 1; }
            else { out.push(b); }
            continue;
        }
        let simple = match next {
            b'n' => Some(b'\n'), b'r' => Some(b'\r'), b't' => Some(b'\t'),
            b'v' => Some(11), b'e' => Some(27), b'f' => Some(12),
            b'\\' | b'$' => Some(next),
            b'"' if kind == LiteralKind::Double => Some(next), _ => None,
        };
        if let Some(value) = simple { out.push(value); j += 1; continue; }
        if matches!(next, b'0'..=b'7') {
            let mut value = 0u16;
            for _ in 0..3 {
                let Some(&d) = raw.get(j) else { break; };
                if !matches!(d, b'0'..=b'7') { break; }
                value = value * 8 + u16::from(d - b'0'); j += 1;
            }
            // PHP warns on overflow; the prototype has no warning channel.
            if value > 255 { return Err(err(pos, "octal escape overflow unsupported")); }
            out.push(value as u8); continue;
        }
        if next == b'x' || next == b'X' {
            let mut k = j + 1;
            let mut value = 0u8;
            for _ in 0..2 {
                let Some(d) = raw.get(k).and_then(|&b| (b as char).to_digit(16)) else { break; };
                value = value * 16 + d as u8; k += 1;
            }
            if k > j + 1 { out.push(value); j = k; continue; }
        }
        if next == b'u' && raw.get(j + 1) == Some(&b'{') {
            j += 2;
            let start = j;
            let mut value = 0u32;
            while let Some(d) = raw.get(j).and_then(|&b| (b as char).to_digit(16)) {
                value = value.checked_mul(16).and_then(|v| v.checked_add(d)).filter(|&v| v <= 0x10ffff).ok_or_else(|| err(pos, "Unicode escape out of range"))?;
                j += 1;
            }
            if j == start || raw.get(j) != Some(&b'}') { return Err(err(pos, "invalid Unicode escape")); }
            j += 1;
            unicode_bytes(value, &mut out);
            continue;
        }
        // PHP preserves the backslash for unknown escape sequences.
        out.push(b);
    }
    ByteString::from_bytes(&out, limit).map_err(|_| err(pos, "string capacity"))
}
