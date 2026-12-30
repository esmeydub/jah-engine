//! Render PHP token spans using PHP's default syntax highlighting colors.
use super::*;

#[derive(Clone, Copy, Eq, PartialEq)]
enum Color {
    Html,
    Default,
    Syntax,
    Comment,
    String,
}

impl Color {
    fn code(self) -> &'static str {
        match self {
            Self::Html => "#000000",
            Self::Default => "#0000BB",
            Self::Syntax => "#007700",
            Self::Comment => "#FF8000",
            Self::String => "#DD0000",
        }
    }
}

struct Markup {
    bytes: Vec<u8>,
    color: Color,
}

impl Markup {
    fn new() -> Self {
        Self {
            bytes: b"<pre><code style=\"color: #000000\">".to_vec(),
            color: Color::Html,
        }
    }

    fn append(&mut self, text: &[u8]) -> R<()> {
        crate::memory::reserve(&mut self.bytes, text.len(), OUTPUT_LIMIT)
            .map_err(|_| "highlight output limit")?;
        self.bytes.extend_from_slice(text);
        Ok(())
    }

    fn set_color(&mut self, color: Color) -> R<()> {
        if self.color == color {
            return Ok(());
        }
        if self.color != Color::Html {
            self.append(b"</span>")?;
        }
        if color != Color::Html {
            self.append(b"<span style=\"color: ")?;
            self.append(color.code().as_bytes())?;
            self.append(b"\">")?;
        }
        self.color = color;
        Ok(())
    }

    fn escaped(&mut self, source: &str, color: Color) -> R<()> {
        if source.is_empty() {
            return Ok(());
        }
        self.set_color(color)?;
        let mut start = 0;
        for (index, byte) in source.bytes().enumerate() {
            let escaped: &[u8] = match byte {
                b'<' => b"&lt;",
                b'>' => b"&gt;",
                b'&' => b"&amp;",
                b'\t' => b"    ",
                b'\r' => b"",
                _ => continue,
            };
            self.append(&source.as_bytes()[start..index])?;
            self.append(escaped)?;
            start = index + 1;
        }
        self.append(&source.as_bytes()[start..])
    }

    fn render(&mut self, mut source: &str, mut php: bool, depth: usize) -> R<()> {
        if depth > 16 {
            return Err("highlight interpolation depth".into());
        }
        let mut member = false;
        while !source.is_empty() {
            if php && source.starts_with("<<<") {
                if let Some((header, body, end, interpolate)) = document(source) {
                    self.escaped(&source[..header], Color::Syntax)?;
                    if interpolate {
                        self.interpolated(&source[header..body], depth)?;
                    } else {
                        self.escaped(&source[header..body], Color::String)?;
                    }
                    self.escaped(&source[body..end], Color::Syntax)?;
                    source = &source[end..];
                    continue;
                }
            }
            let (length, token) = tokens::next_highlight(source, &mut php)?;
            let raw = source.get(..length).ok_or("highlight token boundary")?;
            source = &source[length..];
            let color = match token {
                267 => Color::Html,
                391 | 392 => Color::Comment,
                396 => self.color,
                260..=266 | 393..=395 | 347..=354 => Color::Default,
                269 => Color::String,
                _ if member && raw.as_bytes().first().is_some_and(|byte| identifier(*byte)) => {
                    Color::Default
                }
                _ if raw.starts_with("__") && raw.ends_with("__") => Color::Default,
                _ => Color::Syntax,
            };
            if color == Color::String && matches!(raw.as_bytes().first(), Some(b'"' | b'`')) {
                self.interpolated(raw, depth)?;
            } else {
                self.escaped(raw, color)?;
            }
            if token != 396 {
                member = matches!(token, 388 | 389 | 401);
            }
        }
        Ok(())
    }

    fn interpolated(&mut self, text: &str, depth: usize) -> R<()> {
        let raw = text.as_bytes();
        let (mut start, mut at) = (0, 0);
        while at < raw.len() {
            if raw[at] == b'\\' {
                at = (at + 2).min(raw.len());
                continue;
            }
            if raw[at..].starts_with(b"{$") {
                if let Some(end) = text[at..].find('}').map(|end| at + end) {
                    self.escaped(&text[start..at], Color::String)?;
                    self.escaped("{", Color::Syntax)?;
                    self.render(&text[at + 1..end], true, depth + 1)?;
                    self.escaped("}", Color::Syntax)?;
                    at = end + 1;
                    start = at;
                    continue;
                }
            }
            if raw[at] == b'$' && raw.get(at + 1).is_some_and(|byte| identifier(*byte)) {
                let end = at
                    + 1
                    + raw[at + 1..]
                        .iter()
                        .take_while(|byte| identifier(**byte) || byte.is_ascii_digit())
                        .count();
                self.escaped(&text[start..at], Color::String)?;
                self.escaped(&text[at..end], Color::Default)?;
                at = end;
                start = at;
                continue;
            }
            at += 1;
        }
        self.escaped(&text[start..], Color::String)
    }
}

fn identifier(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte >= 128
}

fn document(source: &str) -> Option<(usize, usize, usize, bool)> {
    let header = source.find('\n')? + 1;
    let marker = source[3..header].trim();
    let interpolate = !marker.starts_with('\'');
    let label = marker.trim_matches(['\'', '"']);
    if label.is_empty()
        || !label
            .bytes()
            .all(|byte| identifier(byte) || byte.is_ascii_digit())
    {
        return None;
    }
    let mut body = header;
    for line in source[header..].split_inclusive('\n') {
        let marker = line.trim_start_matches([' ', '\t']);
        if let Some(suffix) = marker.strip_prefix(label) {
            if suffix
                .as_bytes()
                .first()
                .is_none_or(|byte| !identifier(*byte) && !byte.is_ascii_digit())
            {
                let end = body + line.len() - marker.len() + label.len();
                return Some((header, body, end, interpolate));
            }
        }
        body += line.len();
    }
    None
}

impl Request {
    pub(super) fn highlight_source(
        &mut self,
        frame: &Frame,
        source: &str,
        return_value: bool,
    ) -> R<V> {
        if source.len() > SOURCE_LIMIT {
            return Err("highlight input limit".into());
        }
        self.work = self
            .work
            .checked_sub(source.len())
            .ok_or("highlight work limit")?;
        let mut output = Markup::new();
        output.render(source, false, 0)?;
        output.set_color(Color::Html)?;
        output.append(b"</code></pre>")?;
        let value = V::Bytes(
            ByteString::from_bytes(&output.bytes, OUTPUT_LIMIT).map_err(|_| "highlight output")?,
        );
        if return_value {
            return Ok(value);
        }
        self.emit_value(frame, value)?;
        Ok(V::Bool(true))
    }
}
