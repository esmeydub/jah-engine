//! Locate labels within a lexical scope and retain the enclosing statement.
use super::protected::Protected;
use super::super::*;

pub(in crate::execution::units) enum Landing {
    Label(usize),
    Protected { at: usize, entry: usize, inner: Box<Self> },
    Ticks { at: usize, rate: usize, inner: Box<Self> },
}

pub(super) fn destination(code: &Tokens, name: &str, work: &mut usize, depth: usize) -> R<Option<Landing>> {
    *work = work.checked_sub(code.len() + 1).ok_or("jump work limit")?;
    if depth >= 64 {
        return Err("jump nesting limit".into());
    }
    let mut found = None;
    for (at, token) in code.iter().enumerate() {
        let landing = match token.s() {
            word if word == name && s(code, at + 1) == ":"
                && (at == 0 || matches!(s(code, at - 1), ";" | "{" | ":")) => Some(Landing::Label(at + 2)),
            "try" if s(code, at + 1) == "{" => {
                Protected::parse(&code[at..])?.destination(name, work, depth + 1)?
                    .map(|(entry, inner)| Landing::Protected { at, entry, inner: Box::new(inner) })
            }
            "declare" if s(code, at + 1) == "(" && s(code, at + 2) == "{" => {
                if let Some(rate) = ticks::directive(code[at + 1].body()) {
                    destination(code[at + 2].body(), name, work, depth + 1)?
                        .map(|inner| rate.map(|rate| Landing::Ticks { at, rate, inner: Box::new(inner) })).transpose()?
                } else {
                    None
                }
            }
            _ => None,
        };
        if let Some(landing) = landing {
            if found.replace(landing).is_some() {
                return Err("duplicate label".into());
            }
        }
    }
    Ok(found)
}

impl Request {
    pub(in crate::execution::units) fn execute_block(
        &mut self, frame: &mut Frame, code: &Tokens, cursor: &mut usize,
    ) -> R<Flow> {
        let flow = self.statements(frame, code, cursor)?;
        self.follow_jumps(frame, code, cursor, flow)
    }

    fn follow_jumps(
        &mut self, frame: &mut Frame, code: &Tokens, cursor: &mut usize, mut flow: Flow,
    ) -> R<Flow> {
        while let Flow::Jump(name) = &flow {
            let Some(target) = destination(code, name, &mut self.work, 0)? else { break; };
            flow = self.resume_statement(frame, code, cursor, target)?;
        }
        Ok(flow)
    }

    pub(super) fn enter_at_label(
        &mut self, frame: &mut Frame, code: &Tokens, target: Landing,
    ) -> R<Flow> {
        self.enter(code.len() + 1)?;
        let mut cursor = 0;
        let result = self.resume_statement(frame, code, &mut cursor, target)
            .and_then(|flow| self.follow_jumps(frame, code, &mut cursor, flow));
        self.depth -= 1;
        result
    }

    fn resume_statement(
        &mut self, frame: &mut Frame, code: &Tokens, cursor: &mut usize, target: Landing,
    ) -> R<Flow> {
        let flow = match target {
            Landing::Label(at) => { *cursor = at; Flow::Next }
            Landing::Protected { at, entry, inner } => {
                let (flow, consumed) = self.execute_protected(frame, &code[at..], Some((entry, *inner)))?;
                *cursor = at + consumed;
                flow
            }
            Landing::Ticks { at, rate, inner } => {
                let previous = std::mem::replace(&mut frame.ctx.ticks, rate);
                let result = self.enter_at_label(frame, code[at + 2].body(), *inner);
                frame.ctx.ticks = previous;
                *cursor = at + 3;
                result?
            }
        };
        if matches!(flow, Flow::Next) {
            self.statements(frame, code, cursor)
        } else {
            Ok(flow)
        }
    }
}
