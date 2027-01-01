//! Run a protected statement from its start or an explicit label in an arm.
use super::jumps::{destination, Landing};
use super::super::*;

pub(super) struct Protected<'a> {
    code: &'a Tokens,
    handlers_end: usize,
    cleanup: Option<&'a Tokens>,
}

impl<'a> Protected<'a> {
    pub(super) fn parse(code: &'a Tokens) -> R<Self> {
        let mut handlers_end = 2;
        while s(code, handlers_end) == "catch"
            && s(code, handlers_end + 1) == "(" && s(code, handlers_end + 2) == "{"
        {
            handlers_end += 3;
        }
        let cleanup = (s(code, handlers_end) == "finally" && s(code, handlers_end + 1) == "{")
            .then(|| code[handlers_end + 1].body());
        if handlers_end == 2 && cleanup.is_none() {
            return Err("try requires catch or finally".into());
        }
        Ok(Self { code, handlers_end, cleanup })
    }

    pub(super) fn destination(&self, name: &str, work: &mut usize, depth: usize) -> R<Option<(usize, Landing)>> {
        let mut found = None;
        for entry in std::iter::once(1).chain((2..self.handlers_end).step_by(3).map(|handler| handler + 2)) {
            if let Some(target) = destination(self.code[entry].body(), name, work, depth)? {
                if found.replace((entry, target)).is_some() {
                    return Err("duplicate label".into());
                }
            }
        }
        Ok(found)
    }
}

impl Request {
    pub(in crate::execution::units) fn execute_protected(
        &mut self, frame: &mut Frame, code: &Tokens, target: Option<(usize, Landing)>,
    ) -> R<(Flow, usize)> {
        let region = Protected::parse(code)?;
        let (mut entry, mut target) = match target {
            Some((entry, target)) => (entry, Some(target)),
            None => (1, None),
        };
        let result = loop {
            let body = code[entry].body();
            let mut result = match target.take() {
                Some(target) => self.enter_at_label(frame, body, target),
                None => self.rooted_block(frame, body),
            };
            if entry == 1 {
                let unwind = result.is_err() && self.thrown.is_some() && !self.generators.is_empty();
                if matches!(result, Ok(Flow::Next)) || unwind {
                    if let Err(error) = self.collect_statement(frame) {
                        if self.thrown.is_none() { return Err(error); }
                        result = Err(error);
                    }
                }
                if result.is_err() {
                    if let Some(value) = self.thrown.take() {
                        let class = self.object_class(&value)?;
                        let mut handler = None;
                        for at in (2..region.handlers_end).step_by(3) {
                            let clause = code[at + 1].body();
                            let end = clause.iter().position(|token| token.s().starts_with('$'))
                                .unwrap_or(clause.len());
                            if clause[..end].split(|token| token.s() == "|")
                                .any(|ty| self.is_a(&class, &frame.ctx.resolve(&spelling(ty))))
                            {
                                if end < clause.len() {
                                    self.assign(frame, &clause[end..], value.share())?;
                                }
                                handler = Some(at + 2);
                                break;
                            }
                        }
                        if let Some(handler) = handler {
                            entry = handler;
                            continue;
                        }
                        self.thrown = Some(value);
                    }
                }
            }
            if let Ok(Flow::Jump(name)) = &result {
                if let Some((next, landing)) = region.destination(name, &mut self.work, 0)? {
                    entry = next;
                    target = Some(landing);
                    continue;
                }
            }
            break result;
        };
        if result.is_err() && self.thrown.is_none() {
            return result.map(|flow| (flow, region.handlers_end));
        }
        let consumed = region.handlers_end + if region.cleanup.is_some() { 2 } else { 0 };
        if let Some(cleanup) = region.cleanup {
            let pending = self.thrown.take();
            match self.block(frame, cleanup)? {
                Flow::Next => self.thrown = pending,
                flow => return Ok((flow, consumed)),
            }
        }
        result.map(|flow| (flow, consumed))
    }
}
