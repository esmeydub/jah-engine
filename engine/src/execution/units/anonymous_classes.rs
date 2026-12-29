//! Anonymous class identity combines the lexical parent with the unit's
//! source location and class ordinal. Display names omit the private suffix.
use super::*;

pub(super) fn display(name: &str) -> Option<&str> {
    name.split_once('\0')
        .map(|(prefix, _)| prefix)
        .filter(|prefix| prefix.ends_with("@anonymous"))
}

impl Request {
    pub(super) fn anonymous_class_name(&self, frame: &Frame, header: &Tokens) -> R<String> {
        let first = at(header, 0)?;
        let keyword = s(header, 1);
        let prefix = if matches!(keyword, "extends" | "implements") {
            let end = header[2..].iter().position(|token| matches!(token.s(), "implements" | ","))
                .map_or(header.len(), |index| index + 2);
            frame.ctx.resolve(&spelling(&header[2..end]))
        } else {
            "class".into()
        };
        let line = self.call_trace.line_at(&frame.ctx, first.pos).or_else(|| first.source_line())
            .ok_or("anonymous class source line")?;
        let index = self.call_trace.anonymous_index(&frame.ctx, first.pos)
            .ok_or("anonymous class source index")?;
        Ok(format!("{prefix}@anonymous\0{}:{line}${index:x}", frame.ctx.file.display()))
    }
}
