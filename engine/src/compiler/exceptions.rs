use super::{CompileError, I, K, Parser, err};
use crate::execution::{CatchClause, CatchTypes, ThrowableClass, exceptions::MAX_CATCHES};
use crate::memory::reserve;

impl Parser<'_> {
    pub(super) fn new_throwable(&mut self, class: ThrowableClass, depth: usize, site: usize) -> Result<usize, CompileError> {
        if self.in_method && !self.linking {
            return Err(self.error("Throwable construction outside closed scalar method domain"));
        }
        if class==ThrowableClass::ErrorException {
            let mut args=[None;6];
            if self.eat(K::Lp){
                let names=[b"message".as_slice(),b"code",b"severity",b"filename",b"line",b"previous"].map(Some);
                let bound=self.bind_arguments(&names,0,None,depth)?;
                args.copy_from_slice(&bound[..6]);
            }
            let dst=self.slot()?;
            self.emit_at(I::ErrorExceptionNew{dst,args},site,0)?;
            for slot in args.into_iter().flatten(){self.emit(I::Clear{slot})?;}
            return Ok(dst);
        }
        let args = if self.eat(K::Lp) {
            let names = [Some(b"message".as_slice()), Some(b"code".as_slice()), Some(b"previous".as_slice())];
            let bound = self.bind_arguments(&names, 0, None, depth)?;
            [bound[0], bound[1], bound[2]]
        } else {
            [None; 3]
        };
        let dst = self.slot()?;
        self.emit_at(I::ThrowableNew { dst, class, args }, site, 0)?;
        for slot in args.into_iter().flatten() {
            self.emit(I::Clear { slot })?;
        }
        Ok(dst)
    }

    fn after_braced_block(&self, start: usize) -> Option<usize> {
        if self.ts.get(start)?.k != K::Lb { return None; }
        let mut open = 0;
        for (i, token) in self.ts[start..].iter().enumerate() {
            match token.k {
                K::Lb => open += 1,
                K::Rb => {
                    open -= 1;
                    if open == 0 { return Some(start + i + 1); }
                }
                _ => {}
            }
        }
        None
    }

    // Determine whether to reserve region markers before emitting the body.
    // Lexical tokens distinguish actual braces from strings and inline text.
    fn try_shape(&self) -> Result<(bool, bool), CompileError> {
        let mut cursor = self.after_braced_block(self.at).ok_or_else(|| self.error("expected try block"))?;
        let catches = self.ts.get(cursor).is_some_and(|token| token.k == K::Catch);
        while self.ts.get(cursor).is_some_and(|token| token.k == K::Catch) {
            cursor += 1;
            if self.ts.get(cursor).is_none_or(|token| token.k != K::Lp) {
                return Err(err(self.ts.get(cursor).map_or(self.cur().pos, |token| token.pos), "expected catch signature"));
            }
            let end = self.ts[cursor + 1..].iter().position(|token| matches!(token.k, K::Rp | K::Lb | K::Rb | K::Eof))
                .map(|end| cursor + 1 + end).ok_or_else(|| self.error("expected catch signature"))?;
            if self.ts[end].k != K::Rp { return Err(err(self.ts[end].pos, "expected catch signature")); }
            cursor = self.after_braced_block(end + 1).ok_or_else(|| err(self.ts[end].pos, "expected catch block"))?;
        }
        Ok((catches, self.ts.get(cursor).is_some_and(|token| token.k == K::Finally)))
    }

    pub(super) fn try_statement(&mut self, depth: usize) -> Result<(), CompileError> {
        self.depth(depth)?;
        let (has_catch, has_finally) = self.try_shape()?;
        if !has_catch && !has_finally { return Err(self.error("try requires a catch or finally clause")); }
        let wrapper = if has_finally {
            let marker = self.emit(I::Jump { target: 0 })?;
            self.protected_depth += 1;
            Some(marker)
        } else { None };
        let marker = if has_catch { Some(self.emit(I::Jump { target: 0 })?) } else { None };
        let first_slot = self.slots;
        let first_var = self.vars.len();
        self.block(depth + 1)?;
        if let Some(marker) = marker {
            self.catch_clauses(marker, first_slot, first_var, depth)?;
        }
        if let Some(region) = wrapper {
            self.protected_depth -= 1;
            self.expect(K::Finally)?;
            let protected_cleanup = self.region_cleanup(first_slot, first_var)?;
            let leave = self.emit(I::Leave { target: 0, cleanup: Vec::new() })?;
            let entry = self.code.len();
            let handler_slot = self.slots;
            let handler_vars = self.vars.len();
            self.finally_depth += 1;
            self.block(depth + 1)?;
            self.finally_depth -= 1;
            let handler_cleanup = self.region_cleanup(handler_slot, handler_vars)?;
            let finish = self.emit(I::FinallyEnd { region })?;
            self.patch(leave)?;
            self.code[region] = I::FinallyRegion { entry, finish, protected_cleanup, handler_cleanup };
        }
        Ok(())
    }

    fn region_cleanup(&self, first_slot: usize, first_var: usize) -> Result<Vec<usize>, CompileError> {
        // A named slot belongs to its PHP frame even if the protected
        // region introduced it.
        let mut named = self.vars[first_var..].iter().map(|&(_, slot)| slot).peekable();
        let mut cleanup = Vec::new();
        for slot in first_slot..self.slots {
            if named.peek() == Some(&slot) {
                named.next();
            } else {
                reserve(&mut cleanup, 1, self.limits.slots).map_err(|_| self.error("exception cleanup capacity"))?;
                cleanup.push(slot);
            }
        }
        Ok(cleanup)
    }

    fn catch_clauses(
        &mut self, marker: usize, first_slot: usize, first_var: usize, depth: usize,
    ) -> Result<(), CompileError> {
        let protected_end = self.emit(I::Jump { target: 0 })?;
        let cleanup = self.region_cleanup(first_slot, first_var)?;
        let mut catches = Vec::new();
        let mut exits = [0; MAX_CATCHES];
        while self.eat(K::Catch) {
            reserve(&mut catches, 1, MAX_CATCHES).map_err(|_| self.error("catch clause capacity"))?;
            self.expect(K::Lp)?;
            let mut types = self.catch_type()?;
            while self.eat(K::BitOr) {
                types = types.union(self.catch_type()?);
            }
            let binding = if let K::Var(name) = self.cur().k {
                if self.in_method && (!self.linking || name==b"this") {
                    return Err(self.error("catch variable outside closed scalar method domain"));
                }
                self.take();
                Some(self.variable(name)?)
            } else {
                None
            };
            self.expect(K::Rp)?;
            let target = self.code.len();
            // Exceptional transfer has cleared the protected temporaries.
            // Release their unreachable children before running the handler.
            // A failed constructor never registered its own receiver.
            if self.destructors && !self.method_body && !self.in_method {
                self.drain(false, self.cur().pos)?;
            }
            self.block(depth + 1)?;
            exits[catches.len()] = self.emit(I::Jump { target: 0 })?;
            catches.push(CatchClause { types, target, binding });
        }
        self.patch(protected_end)?;
        for &exit in &exits[..catches.len()] {
            self.patch(exit)?;
        }
        self.code[marker] = I::TryRegion { protected_end, after: self.code.len(), catches, cleanup };
        Ok(())
    }

    fn catch_type(&mut self) -> Result<CatchTypes, CompileError> {
        self.eat(K::NamespaceSeparator);
        let token = self.take();
        let K::Name(name) = token.k else { return Err(err(token.pos, "expected catch class name")); };
        let mut namespaced = false;
        while self.eat(K::NamespaceSeparator) {
            let part = self.take();
            if !matches!(part.k, K::Name(_)) {
                return Err(err(part.pos, "expected catch class name"));
            }
            namespaced = true;
        }
        // Current arithmetic faults all belong to the global PHP class table.
        Ok(if namespaced { CatchTypes::default() } else { CatchTypes::for_class(name) })
    }
}

// Dynamic callback argument binding currently raises PHP throwables in the
// request interpreter. Keep active handlers available before dispatch.
pub(super) fn protects_array_callback(code: &[I]) -> bool {
    let mut protected_end = 0;
    for (pc, instruction) in code.iter().enumerate() {
        match instruction {
            I::TryRegion { protected_end: end, .. } => protected_end = protected_end.max(*end),
            I::FinallyRegion { entry, .. } => protected_end = protected_end.max(*entry),
            I::DynamicArrayCall { .. } if pc < protected_end => return true,
            _ => {}
        }
    }
    false
}
