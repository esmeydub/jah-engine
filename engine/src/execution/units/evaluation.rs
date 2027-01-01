//! Request-local dynamic PHP. Reuse the parser, frame, and cumulative limits.
//! A dynamic unit is neither a file dependency nor a worker cache entry.
use super::{Context, Flow, Frame, Request, Scope, Tokens, R, SOURCE_LIMIT, T, V};
use std::rc::Rc;
const PREFIX: &[u8] = b"<?php ";
fn source(body: &[u8], remaining: &mut usize) -> R<Vec<u8>> {
    let size = body
        .len()
        .checked_add(PREFIX.len())
        .filter(|&n| n <= SOURCE_LIMIT)
        .ok_or("evaluation size limit")?;
    *remaining = remaining.checked_sub(size).ok_or("unit byte limit")?;
    let mut code = Vec::new();
    code.try_reserve_exact(size)
        .map_err(|_| "evaluation allocation")?;
    code.extend_from_slice(PREFIX);
    code.extend_from_slice(body);
    Ok(code)
}
impl Request {
    pub(super) fn evaluate_source(&mut self, f: &mut Frame, arg: &Tokens, site: &T) -> R<V> {
        let value = self.eval(f, arg)?;
        let V::Bytes(body) = value else {
            return Err("evaluation requires string".into());
        };
        if body.as_bytes().is_empty() {
            return Ok(V::Bool(false));
        }
        self.loads += 1;
        if self.loads > 768 {
            return Err("unit load limit".into());
        }
        let code = source(body.as_bytes(), &mut self.remaining)?;
        let unit = crate::compiler::units::scan_prepared(&code);
        let mut file = f.ctx.file.as_os_str().to_owned();
        file.push(format!(
            "({}) : eval()'d code",
            site.source_line().unwrap_or(1)
        ));
        let file = Rc::new(std::path::PathBuf::from(file));
        let origin = match &unit {
            Ok(unit) => self.call_trace.source_with_lines(file.clone(), unit.line_starts.clone()),
            Err(_) => self.call_trace.source(file.clone(), &code),
        };
        let needs_parser_check = unit.as_ref().map_or(true, |unit| unit.code.iter().any(|token| {
            matches!(token.s(), "function" | "class" | "enum" | "interface" | "trait")
        }));
        if needs_parser_check {
            self.work = self.work.checked_sub(code.len()).ok_or("evaluation syntax work")?;
            if let Some((offset, message)) = crate::compiler::eval_parse_error(&code) {
                let site = self.call_trace.eval_location(origin, offset as u32);
                let error = self.native_exception("ParseError", String::from_utf8_lossy(message.as_bytes()).into_owned());
                self.call_trace.site = site;
                return error;
            }
        }
        let unit = unit?;
        self.call_trace.register_declarations(origin, &unit);
        let ctx = Context(Rc::new(Scope {
            file,
            source: Some(origin),
            class: f.ctx.class.clone(),
            called: f.ctx.called.clone(),
            ..Default::default()
        }));
        let old = std::mem::replace(&mut f.ctx, ctx);
        let result = self.validate_unit_initializers(&f.ctx, &unit.code)
            .and_then(|()| self.block(f, &unit.code));
        f.ctx = old;
        match result? {
            Flow::Next => Ok(V::Null),
            Flow::Return(v) => Ok(v),
            _ => Err("invalid evaluation flow".into()),
        }
    }
}
#[cfg(test)]
mod tests;

pub(super) mod literal_table;
