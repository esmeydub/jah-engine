//! Lower by-value list assignments without rewriting source or evaluating
//! destination expressions before the RHS. Hidden registers carry ordinary
//! COW values; the existing operand inventory tracks all reads and writes.
use super::{err, CompileError, Parser, K, I, Value, prec};

pub(super) const SCAN_WORK: usize = 16 * 1024 * 1024;

impl<'a> Parser<'a> {
    fn pattern_scan(&mut self, at: usize) -> Result<K<'a>, CompileError> {
        let t = self.ts.get(at).copied().ok_or_else(|| self.error("unterminated destructuring"))?;
        self.destructure_work = self.destructure_work.checked_sub(1)
            .ok_or_else(|| err(t.pos, "destructuring scan limit"))?;
        Ok(t.k)
    }

    // Look ahead only across the corresponding bracket family. On ordinary
    // array literals no instructions are emitted and the parser is untouched.
    pub(super) fn destructure_ahead(&mut self) -> Result<Option<usize>, CompileError> {
        let (open, close, start) = match self.cur().k {
            K::List => {
                if self.ts.get(self.at + 1).is_none_or(|t| t.k != K::Lp) {
                    return Err(self.error("expected list parentheses"));
                }
                (K::Lp, K::Rp, self.at + 1)
            },
            K::Ls => (K::Ls, K::Rs, self.at),
            _ => return Ok(None),
        };
        let mut depth = 1usize;
        let mut cursor = start + 1;
        loop {
            let k = self.pattern_scan(cursor)?;
            if k == open { depth += 1; }
            if k == close { depth -= 1; }
            if depth == 0 { break; }
            if k == K::Eof { return Err(self.error("unterminated destructuring or literal")); }
            cursor += 1;
        }
        if self.ts.get(cursor + 1).is_some_and(|t| t.k == K::Assign) {
            Ok(Some(cursor))
        } else if open == K::Lp {
            Err(self.error("list requires an assignment"))
        } else { Ok(None) }
    }

    // An explicit key may contain calls, literals, or other expressions.
    // Arrows inside nested expressions do not belong to the current item.
    fn keyed_item(&mut self, close: K<'a>) -> Result<bool, CompileError> {
        let mut at = self.at;
        let mut nesting = [0usize; 3];
        loop {
            let k = self.pattern_scan(at)?;
            if nesting == [0; 3] {
                if k == K::Arrow { return Ok(true); }
                if k == K::Comma || k == close { return Ok(false); }
            }
            let change = match k {
                K::Lp => Some((0, true)), K::Rp => Some((0, false)),
                K::Ls => Some((1, true)), K::Rs => Some((1, false)),
                K::Lb => Some((2, true)), K::Rb => Some((2, false)),
                K::Eof | K::Semi | K::NamespaceBoundary => return Err(self.error("unterminated destructuring item")),
                _ => None,
            };
            if let Some((index, open)) = change {
                nesting[index] = if open { nesting[index] + 1 } else {
                    nesting[index].checked_sub(1).ok_or_else(|| self.error("unbalanced destructuring item"))?
                };
            }
            at += 1;
        }
    }

    fn retire_destructure_temporary(&mut self, slot: usize) -> Result<(), CompileError> {
        if !self.vars.iter().any(|(_, named)| *named == slot) {
            self.emit(I::Clear { slot })?;
        }
        Ok(())
    }

    pub(super) fn destructure_assignment(&mut self, end: usize, depth: usize) -> Result<usize, CompileError> {
        self.depth(depth)?;
        let start = self.at;
        let long = self.cur().k == K::List;
        // The RHS is executed exactly once, before any key or lvalue effect.
        // The assignment expression returns this snapshot, even if a target
        // replaces the variable used as the RHS.
        self.at = end + 2;
        let source = self.expr(prec::ASSIGN, depth + 1)?;
        let resume = self.at;
        let mut diagnostic_site = self.ts[resume.saturating_sub(1)].pos;
        let snapshot = self.slot()?;
        self.emit(I::Copy { dst: snapshot, src: source })?;
        self.retire_destructure_temporary(source)?;
        self.at = start;
        self.destructure_pattern(snapshot, long, depth + 1, &mut diagnostic_site)?;
        if self.at != end + 1 { return Err(self.error("destructuring boundary mismatch")); }
        self.at = resume;
        Ok(snapshot)
    }

    pub(super) fn foreach_destructure_ahead(&self) -> bool {
        matches!(self.cur().k, K::List | K::Ls) ||
            (matches!(self.cur().k, K::Var(_)) &&
             self.ts.get(self.at + 1).is_some_and(|t| t.k == K::Arrow) &&
             self.ts.get(self.at + 2).is_some_and(|t| matches!(t.k, K::List | K::Ls)))
    }

    pub(super) fn foreach_destructure(&mut self, src: usize, site: usize, depth: usize) -> Result<(), CompileError> {
        if self.closed_foreach {
            return Err(self.error("destructuring outside closed foreach reference domain"));
        }
        let key_target = if matches!(self.cur().k, K::Var(_)) {
            let target = self.named_slot()?;
            self.expect(K::Arrow)?;
            Some(target)
        } else { None };
        let snapshot = self.slot()?;
        self.emit_at(I::Copy { dst: snapshot, src }, site, 0)?;
        self.retire_destructure_temporary(src)?;
        let cursor = self.constant(Value::Int(0))?;
        let value = self.slot()?;
        let key = if key_target.is_some() { Some(self.slot()?) } else { None };
        let head = self.code.len();
        let next = self.emit_at(I::ForeachNext { snapshot, cursor, key, value, end: 0 }, site, 0)?;
        let mut diagnostic_site = self.cur().pos;
        let long = self.cur().k == K::List;
        self.destructure_pattern(value, long, depth + 1, &mut diagnostic_site)?;
        self.expect(K::Rp)?;
        // PHP publishes the key after assigning the destructured values. A
        // hidden key register preserves the previous key during key effects.
        self.emit(I::Clear { slot: value })?;
        if let (Some(dst), Some(src)) = (key_target, key) {
            self.emit(I::Copy { dst, src })?;
            self.emit(I::Clear { slot: src })?;
        }
        self.begin_loop(head, Some((snapshot, cursor)))?;
        self.loop_body(depth + 1, K::EndForeach)?;
        self.emit(I::Jump { target: head })?;
        self.patch(next)?;
        self.end_loop()?;
        self.emit(I::Clear { slot: snapshot })?;
        self.emit(I::Clear { slot: cursor })?;
        Ok(())
    }

    fn destructure_pattern(&mut self, source: usize, long: bool, depth: usize, diagnostic_site: &mut usize) -> Result<(), CompileError> {
        self.depth(depth)?;
        let close = if long {
            self.expect(K::List)?;
            self.expect(K::Lp)?;
            K::Rp
        } else { self.expect(K::Ls)?; K::Rs };
        let mut position = 0i64;
        let mut keyed = None;
        let mut assigned = false;
        while self.cur().k != close {
            let site = self.cur().pos;
            if self.eat(K::Comma) {
                if keyed == Some(true) { return Err(err(site, "empty entry in keyed destructuring")); }
                keyed = Some(false);
                position += 1;
                continue;
            }
            let explicit = self.keyed_item(close)?;
            if keyed.is_some_and(|kind| kind != explicit) {
                return Err(err(site, "mixed keyed and positional destructuring"));
            }
            keyed = Some(explicit);
            let key = if explicit {
                let key = self.expr(0, depth + 1)?;
                self.expect(K::Arrow)?;
                key
            } else { self.constant(Value::Int(position))? };
            if explicit { *diagnostic_site = site; }
            let fetched = self.slot()?;
            self.emit_at(I::DestructureGet { dst: fetched, array: source, key }, *diagnostic_site, 0)?;
            self.retire_destructure_temporary(key)?;
            if matches!(self.cur().k, K::List | K::Ls) {
                if (self.cur().k == K::List) != long {
                    return Err(self.error("mixed list and bracket destructuring"));
                }
                self.destructure_pattern(fetched, long, depth + 1, diagnostic_site)?;
            } else {
                // References require a different owner/element contract and
                // are intentionally not admitted by this by-value operation.
                let root = self.named_slot()?;
                let name = if self.eat(K::Member) { Some(self.property_name()?) } else { None };
                let dimension = self.eat(K::Ls);
                let (parents, key) = if dimension { self.write_path(depth + 1)? } else { (Vec::new(), None) };
                if let Some(key) = key {
                    self.emit_at(I::DimensionAssign {
                        root, property: name, parents, key, src: fetched, result: None,
                    }, site, 0)?;
                } else {
                    self.assignment_store(root, name, parents, key, dimension, fetched, site)?;
                }
                *diagnostic_site = self.ts[self.at.saturating_sub(1)].pos;
            }
            self.emit(I::Clear { slot: fetched })?;
            assigned = true;
            position += 1;
            if self.cur().k == close { break; }
            self.expect(K::Comma)?;
        }
        self.expect(close)?;
        if !assigned { return Err(self.error("empty destructuring pattern")); }
        Ok(())
    }
}
