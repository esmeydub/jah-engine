//! Alternative statement grammar. Both forms emit the same bounded control
//! flow and share the loop contexts, cleanup and lifetime verification.
//! End keywords are real tokens, not textual replacements of PHP source.
use super::{CompileError, Parser, K, I};

impl<'a> Parser<'a> {
    fn alternative_body(&mut self, depth: usize, stops: &[K<'a>]) -> Result<(), CompileError> {
        self.depth(depth)?;
        while !stops.contains(&self.cur().k) {
            if self.cur().k == K::Eof {
                return Err(self.error("unterminated alternative control body"));
            }
            self.statement(depth)?;
        }
        Ok(())
    }

    pub(super) fn loop_body(&mut self, depth: usize, close: K<'a>) -> Result<(), CompileError> {
        if !self.eat(K::Colon) {
            return self.control_body(depth);
        }
        self.alternative_body(depth, &[close])?;
        self.expect(close)?;
        self.expect(K::Semi)
    }

    // The caller already emitted the false edge for the initial condition.
    // Match elseif/else only after parsing complete nested statements. This
    // preserves dangling-else binding and rejects mixed syntax at each arm.
    pub(super) fn alternative_if(&mut self, depth: usize, false_edge: usize) -> Result<(), CompileError> {
        self.depth(depth)?;
        self.alternative_body(depth + 1, &[K::ElseIf, K::Else, K::EndIf])?;
        if self.eat(K::ElseIf) {
            let end = self.emit(I::Jump { target: 0 })?;
            self.patch(false_edge)?;
            let src = self.condition(depth + 1)?;
            self.expect(K::Colon)?;
            let next = self.emit(I::JumpIfFalse { src, target: 0 })?;
            self.alternative_if(depth + 1, next)?;
            self.patch(end)?;
        } else if self.eat(K::Else) {
            let end = self.emit(I::Jump { target: 0 })?;
            self.patch(false_edge)?;
            self.expect(K::Colon)?;
            self.alternative_body(depth + 1, &[K::EndIf])?;
            self.expect(K::EndIf)?;
            self.expect(K::Semi)?;
            self.patch(end)?;
        } else {
            self.expect(K::EndIf)?;
            self.expect(K::Semi)?;
            self.patch(false_edge)?;
        }
        Ok(())
    }

    pub(super) fn switch_label_separator(&mut self) -> Result<(), CompileError> {
        if self.eat(K::Colon) { Ok(()) } else { self.expect(K::Semi) }
    }
}

// The namespace prepass must not consume an import or namespace declaration
// from an alternative control body as though it were a file-scope declaration.
// Track the same lexical depth as ordinary braces. The parser above is still
// responsible for complete statement grammar and dangling-else semantics.
pub(super) fn end_for_header<'a>(kind: K<'a>) -> Option<K<'a>> {
    match kind {
        K::If => Some(K::EndIf),
        K::While => Some(K::EndWhile),
        K::For => Some(K::EndFor),
        K::Foreach => Some(K::EndForeach),
        K::Switch => Some(K::EndSwitch),
        _ => None,
    }
}
pub(super) fn is_end(kind: K<'_>) -> bool {
    matches!(kind, K::EndIf | K::EndWhile | K::EndFor | K::EndForeach | K::EndSwitch)
}
