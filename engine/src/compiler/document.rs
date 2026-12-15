//! PHP document literals. Scan the original source, then strip indentation
//! into bounded owned buffers before the existing string compiler runs.
use super::{err, ident, ident_more, string_literal::{self, LiteralKind}, CompileError, K, SOURCE_LIMIT};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Document<'a> {
    body: &'a [u8],
    pub(super) indent: &'a [u8],
    pub(super) origin: usize,
    pub(super) kind: LiteralKind,
}

fn newline(s: &[u8], at: usize) -> usize {
    match s.get(at..) {
        Some([b'\r', b'\n', ..]) => 2,
        Some([b'\n' | b'\r', ..]) => 1,
        _ => 0,
    }
}

fn line_end(s: &[u8], start: usize) -> usize {
    start + s[start..].iter().position(|&b| matches!(b, b'\r' | b'\n')).unwrap_or(s.len() - start)
}

pub(super) fn scan<'a>(s: &'a [u8], i: &mut usize, pos: usize) -> Result<Document<'a>, CompileError> {
    let mut at = *i + 3;
    while matches!(s.get(at), Some(b' ' | b'\t')) { at += 1; }
    let quote = s.get(at).copied().filter(|&b| matches!(b, b'\'' | b'"'));
    if quote.is_some() { at += 1; }
    let first = at;
    if !s.get(at).is_some_and(|&b| ident(b)) { return Err(err(pos, "invalid document label")); }
    at += 1;
    while s.get(at).is_some_and(|&b| ident_more(b)) { at += 1; }
    let label = &s[first..at];
    if let Some(quote) = quote {
        if s.get(at) != Some(&quote) { return Err(err(at, "invalid quoted document label")); }
        at += 1;
    }
    let width = newline(s, at);
    if width == 0 { return Err(err(at, "document opener requires newline")); }
    let origin = at + width;
    at = origin;
    let kind = if quote == Some(b'\'') { LiteralKind::Nowdoc } else { LiteralKind::Heredoc };
    loop {
        let end = line_end(s, at);
        let mut lead = at;
        while lead < end && matches!(s[lead], b' ' | b'\t') { lead += 1; }
        if s[lead..end].starts_with(label) {
            let after = lead + label.len();
            // PHP labels cannot end in the middle of an identifier (including
            // extended bytes, even though this frontend only admits ASCII labels).
            if !s.get(after).is_some_and(|&b| ident_more(b) || b >= 0x80) {
                let indent = &s[at..lead];
                if indent.first().is_some_and(|&b| indent.iter().any(|&c| c != b)) {
                    // Report the first mixed prefix when the body already contains
                    // the conflicting whitespace, otherwise point to the delimiter.
                    let mut line = origin;
                    while line < at {
                        let end = line_end(s,line);
                        for &byte in s[line..end].iter().take(indent.len()) {
                            if !matches!(byte,b' '|b'\t'){break}
                            if byte!=indent[0]{return Err(err(line,"mixed document closing indentation"))}
                        }
                        line=end+newline(s,end);
                    }
                    return Err(err(at, "mixed document closing indentation"));
                }
                let body_end = if at == origin { origin }
                    else if s[..at].ends_with(b"\r\n") { at - 2 }
                    else { at - 1 };
                *i = after;
                return Ok(Document { body: &s[origin..body_end], indent, origin, kind });
            }
        }
        let width = newline(s, end);
        if width == 0 { return Err(err(pos, "unterminated document literal")); }
        at = end + width;
    }
}

pub(super) struct Prepared {
    bytes: Vec<u8>,
    kind: LiteralKind,
    pub(super) origin: usize,
    interpolated: bool,
}
impl Prepared {
    pub(super) fn kind(&self) -> K<'_> {
        if self.interpolated { K::Interpolated(&self.bytes, self.origin, self.kind) }
        else { K::Str(&self.bytes, self.kind) }
    }
}

fn prepare(doc: Document<'_>) -> Result<Prepared, CompileError> {
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(doc.body.len()).map_err(|_| err(doc.origin, "document reservation"))?;
    let mut at = 0;
    while at < doc.body.len() {
        let end = line_end(doc.body, at);
        let next = end + newline(doc.body, end);
        let mut start = at;
        for &expected in doc.indent {
            if start == end { break; } // An empty line may have less indentation.
            if doc.body[start] != expected {
                return Err(err(doc.origin + start, "invalid document body indentation"));
            }
            start += 1;
        }
        bytes.extend_from_slice(&doc.body[start..next]);
        at = next;
    }
    let mut interpolated = false;
    if doc.kind == LiteralKind::Heredoc {
        let mut cursor = 0;
        while cursor < bytes.len() {
            let (_, part) = string_literal::next_fragment(&bytes, &mut cursor, doc.origin)?;
            interpolated |= part.is_some();
        }
    }
    Ok(Prepared { bytes, kind: doc.kind, origin: doc.origin, interpolated })
}

// All document bodies are disjoint slices of the bounded source. Their
// normalized buffers sum to at most SOURCE_LIMIT bytes, never grow it, and
// live only for the compilation. Token positions remain in the original file.
pub(super) fn prepare_all(docs: &[Document<'_>]) -> Result<Vec<Prepared>, CompileError> {
    let mut result = Vec::new();
    let mut total = 0usize;
    result.try_reserve_exact(docs.len()).map_err(|_| err(0, "document buffer capacity"))?;
    for &doc in docs {
        total = total.checked_add(doc.body.len()).filter(|&n| n <= SOURCE_LIMIT)
            .ok_or_else(|| err(doc.origin, "document byte limit"))?;
        result.push(prepare(doc)?);
    }
    Ok(result)
}
