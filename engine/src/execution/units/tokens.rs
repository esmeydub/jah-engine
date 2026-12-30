//! PHP 8.4 token numbers are part of the public tokenizer API.
//! Keep comments, newlines and whitespace, unlike the parser's scanner.
use super::*;
fn word_id(s: &str) -> i64 {
    match s.to_ascii_lowercase().as_str() {
        "namespace" => 342,
        "extends" => 340,
        "implements" => 341,
        "abstract" => 322,
        "final" => 323,
        "private" => 324,
        "protected" => 325,
        "public" => 326,
        "readonly" => 330,
        "var" => 331,
        "class" => 336,
        "trait" => 337,
        "interface" => 338,
        "enum" => 339,
        "use" => 318,
        "as" => 301,
        "function" => 310,
        "fn" => 311,
        "const" => 312,
        "static" => 321,
        "declare" => 299,
        "return" => 313,
        "array" => 344,
        "callable" => 345,
        "new" => 284,
        "if" => 287,
        "else" => 289,
        "elseif" => 288,
        "echo" => 291,
        "foreach" => 297,
        "for" => 295,
        "while" => 293,
        "__dir__" => 348,
        "__file__" => 347,
        "__class__" => 349,
        "__namespace__" => 354,
        "isset" => 333,
        "empty" => 334,
        "throw" => 317,
        "try" => 314,
        "catch" => 315,
        "finally" => 316,
        "require" => 275,
        "require_once" => 276,
        "include" => 272,
        "include_once" => 273,
        "instanceof" => 283,
        "match" => 306,
        "default" => 305,
        "case" => 304,
        "list" => 343,
        "yield" => 281,
        "clone" => 285,
        "unset" => 332,
        "global" => 320,
        _ => 262,
    }
}
fn ident(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_' || b >= 128
}
fn name(s: &[u8]) -> usize {
    s.iter()
        .take_while(|&&b| ident(b) || b.is_ascii_digit())
        .count()
}
pub(super) fn next_highlight(s: &str, php: &mut bool) -> R<(usize, i64)> {
    if *php {
        let raw = s.as_bytes();
        if matches!(raw[0], b'\'' | b'"' | b'`') {
            let quote = raw[0];
            let mut index = 1;
            while index < raw.len() {
                if raw[index] == quote {
                    return Ok((index + 1, 269));
                }
                index += 1 + usize::from(raw[index] == b'\\');
            }
            return Ok((raw.len(), 269));
        }
        if raw[0].is_ascii_digit() || raw[0] == b'.' && raw.get(1).is_some_and(u8::is_ascii_digit) {
            return Ok((highlight_number(raw), 260));
        }
    }
    next(s, php)
}

fn highlight_number(raw: &[u8]) -> usize {
    let digits = |bytes: &[u8]| bytes.iter().take_while(|byte| byte.is_ascii_digit() || **byte == b'_').count();
    if raw.first() == Some(&b'0') {
        if let Some(radix) = raw.get(1).map(u8::to_ascii_lowercase) {
            let limit = match radix { b'b' => 2, b'o' => 8, b'x' => 16, _ => 0 };
            if limit > 0 {
                let length = raw[2..].iter().take_while(|byte| {
                    **byte == b'_' || char::from(**byte).is_digit(limit)
                }).count();
                if length > 0 { return length + 2; }
            }
        }
    }
    let mut end = digits(raw);
    if raw.get(end) == Some(&b'.') {
        end += digits(&raw[end + 1..]) + 1;
    }
    if matches!(raw.get(end), Some(b'e' | b'E')) {
        let start = end + 1 + usize::from(matches!(raw.get(end + 1), Some(b'+' | b'-')));
        let exponent = digits(&raw[start..]);
        if exponent != 0 { end = start + exponent; }
    }
    end
}

fn next(s: &str, php: &mut bool) -> R<(usize, i64)> {
    let b = s.as_bytes();
    if !*php {
        if s.starts_with("<?=") {
            *php = true;
            return Ok((3, 394));
        }
        if s.get(..5).is_some_and(|x| x.eq_ignore_ascii_case("<?php"))
            && (b.len() == 5 || b[5].is_ascii_whitespace())
        {
            *php = true;
            return Ok((
                if b.get(5..7) == Some(b"\r\n") {
                    7
                } else {
                    b.len().min(6)
                },
                393,
            ));
        }
        let n = b[1..]
            .windows(2)
            .position(|w| w == b"<?")
            .map_or(b.len(), |i| i + 1);
        return Ok((n, 267));
    }
    if s.starts_with("?>") {
        *php = false;
        return Ok((
            if s.starts_with("?>\r\n") {
                4
            } else if matches!(b.get(2), Some(b'\r' | b'\n')) {
                3
            } else {
                2
            },
            395,
        ));
    }
    if b[0].is_ascii_whitespace() {
        return Ok((
            b.iter().take_while(|v| v.is_ascii_whitespace()).count(),
            396,
        ));
    }
    if s.starts_with("/*") {
        return Ok((
            s[2..].find("*/").map_or(b.len(), |i| i + 4),
            if s.starts_with("/**") && b.get(3).is_some_and(u8::is_ascii_whitespace) {
                392
            } else {
                391
            },
        ));
    }
    if s.starts_with("//") || s.starts_with('#') && !s.starts_with("#[") {
        return Ok((
            s.find(['\r', '\n'])
                .unwrap_or(b.len())
                .min(s.find("?>").unwrap_or(b.len())),
            391,
        ));
    }
    if matches!(b[0], b'\'' | b'"') {
        let mut i = 1;
        while i < b.len() {
            if b[i] == b[0] {
                return Ok((i + 1, 269));
            }
            if b[i] == b'\\' {
                i += 1
            } else if b[0] == b'"' && b[i] == b'$' {
                return Err("token interpolation".into());
            }
            i += 1;
        }
        return Err("quoted token".into());
    }
    if b[0] == b'$' && b.get(1).is_some_and(|&x| ident(x)) {
        return Ok((1 + name(&b[1..]), 266));
    }
    if ident(b[0]) || b[0] == b'\\' {
        let mut n = name(b);
        while b.get(n) == Some(&b'\\') && b.get(n + 1).is_some_and(|&x| ident(x)) {
            n += 1 + name(&b[n + 1..]);
        }
        if n == 0 {
            return Ok((1, 402));
        }
        let w = &s[..n];
        return Ok((
            n,
            if b[0] == b'\\' {
                263
            } else if w.starts_with("namespace\\") {
                264
            } else if w.contains('\\') {
                265
            } else {
                word_id(w)
            },
        ));
    }
    if b[0].is_ascii_digit() {
        return Ok((
            b.iter()
                .take_while(|&&v| v.is_ascii_digit() || v == b'_')
                .count(),
            260,
        ));
    }
    for (op, id) in [
        ("!==", 373),
        ("===", 372),
        ("...", 403),
        ("?->", 389),
        ("=>", 390),
        ("->", 388),
        ("::", 401),
        ("??", 404),
        ("==", 370),
        ("!=", 371),
        ("<=", 374),
        (">=", 375),
        ("&&", 369),
        ("||", 368),
        ("++", 379),
        ("--", 380),
        ("#[", 355),
        ("+=", 356),
        ("-=", 357),
        (".=", 360),
    ] {
        if s.starts_with(op) {
            return Ok((op.len(), id));
        }
    }
    Ok((1, 0))
}
impl Request {
    pub(super) fn tokenize(&mut self, mut src: &str) -> R<V> {
        let mut list = self.array();
        let mut line = 1;
        let mut php = false;
        let mut prev = 0;
        if src.len() > SOURCE_LIMIT {
            return Err("token input limit".into());
        }
        while !src.is_empty() {
            let (n, mut id) = next(src, &mut php)?;
            self.work = self.work.checked_sub(n + 1).ok_or("token budget")?;
            let raw = src.get(..n).ok_or("token boundary")?;
            if (prev == 388 || prev == 389 || prev == 401) && ident(raw.as_bytes()[0]) {
                id = 262
            }
            if !matches!(id, 391 | 392 | 396) {
                prev = id
            }
            let v = if id == 0 {
                text(raw)?
            } else {
                self.list(&[V::Int(id), text(raw)?, V::Int(line)])?
            };
            list.append(v).map_err(|_| "token count")?;
            line += raw.bytes().filter(|&x| x == b'\n').count() as i64;
            src = &src[n..];
        }
        Ok(V::Array(list))
    }
}
