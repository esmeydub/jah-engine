//! Non-local control flow stays inside one request.
use super::{s, string, Flow, Frame, Request, Tokens, OUTPUT_LIMIT, R, V};
pub(super) fn label(word: &str) -> bool {
    let mut it = word.bytes();
    it.next()
        .is_some_and(|b| b == b'_' || b.is_ascii_alphabetic() || b >= 128)
        && it.all(|b| b == b'_' || b.is_ascii_alphanumeric() || b >= 128)
}
fn destination(t: &Tokens, name: &str) -> R<Option<usize>> {
    let mut found = None;
    for (at, token) in t.iter().enumerate() {
        if token.s() == name
            && s(t, at + 1) == ":"
            && (at == 0 || matches!(s(t, at - 1), ";" | "{" | ":"))
        {
            if found.replace(at + 2).is_some() {
                return Err("duplicate label".into());
            }
        }
    }
    Ok(found)
}
impl Request {
    pub(super) fn execute_block(&mut self, f: &mut Frame, t: &Tokens, i: &mut usize) -> R<Flow> {
        loop {
            let flow = self.statements(f, t, i)?;
            let Flow::Jump(name) = &flow else {
                return Ok(flow);
            };
            self.work = self
                .work
                .checked_sub(t.len() + 1)
                .ok_or("jump work limit")?;
            // Only search the current scope. Propagate outward without entering
            // a sibling loop, function or switch.
            let Some(target) = destination(t, name)? else {
                return Ok(flow);
            };
            *i = target;
        }
    }
    pub(super) fn emit_value(&mut self, f: &Frame, mut val: V) -> R<()> {
        if matches!(val, V::Object(_) | V::Array(_)) || self.settings.precision() != 14 && matches!(val, V::Float(_)) {
            val = self.cast_value(f,"string",val)?;
        }
        let text;
        let bytes = if let V::Bytes(ref b) = val {
            b.as_bytes()
        } else {
            text = string(&val)?;
            text.as_bytes()
        };
        crate::memory::reserve(&mut self.output, bytes.len(), OUTPUT_LIMIT)
            .map_err(|_| "output limit")?;
        self.output.extend_from_slice(bytes);
        Ok(())
    }
    pub(super) fn terminate(&mut self, f: &mut Frame, body: &Tokens) -> R<Flow> {
        let arg = if body.len() == 1 && s(body, 0) == "(" {
            body[0].body()
        } else {
            body
        };
        let status = if arg.is_empty() {
            0
        } else {
            let val = self.eval(f, arg)?;
            match val {
                V::Int(n) => i32::from(n as u8),
                other => {
                    self.emit_value(f, other)?;
                    0
                }
            }
        };
        self.exit_status = Some(status);
        self.thrown = None;
        Err("request terminated".into())
    }
}

#[cfg(test)]
mod tests;
