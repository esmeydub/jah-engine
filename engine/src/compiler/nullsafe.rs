//! Lower nullsafe reads to ordinary verified branches. A chain is not an
//! eagerly computed value until it reaches a consumer, including through
//! transparent parentheses. Arguments and offset keys are behind the guard.
use super::{CompileError, Parser, K, I, Value};

#[derive(Default)]
pub(super) struct Chain {
    pub(super) guards: Vec<Guard>,
    pub(super) last: AccessKind,
}

pub(super) struct Guard {
    pub(super) pc: usize,
    pub(super) branch: usize,
    pub(super) result: usize,
    pub(super) method: bool,
    pub(super) named_receiver: bool,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum AccessKind { #[default] Base, Property, Dimension, Method }

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum QuietMode { Coalesce, Isset, Empty }

impl<'a> Parser<'a> {
    pub(super) fn postfix_access(&mut self, mut receiver: usize, depth: usize,
                                chain: &mut Chain, isset: bool) -> Result<(usize, AccessKind), CompileError> {
        let mut last = AccessKind::Base;
        loop {
            if self.linking && self.cur().k==K::Lp && !isset {
                receiver=self.dynamic_function_call(receiver,depth+1,self.cur().pos)?;
                last=AccessKind::Method;
                continue
            }
            if self.eat(K::Ls) {
                receiver = self.read_dimension(receiver, depth, false)?;
                last = AccessKind::Dimension;
                if !chain.guards.is_empty() { chain.last = last; }
                continue;
            }
            let k = self.cur().k;
            if !matches!(k, K::Member | K::NullsafeMember) { break; }
            let site = self.take().pos;
            let name = self.property_name()?;
            let method = self.cur().k == K::Lp;
            // Keep the pre-existing receiver invariant of instance bodies.
            // $this cannot be null; testing it would expose a reserved slot.
            let this_receiver = self.in_method && receiver == 0;
            let guard = if k == K::NullsafeMember && !this_receiver {
                let test = self.slot()?;
                let pc = self.emit_at(I::NullsafeCheck { dst: test, src: receiver }, site, 0)?;
                let branch = self.emit(I::JumpIfFalse { src: test, target: 0 })?;
                Some((pc, branch, self.vars.iter().any(|(_,slot)| *slot == receiver)))
            } else { None };
            if method {
                if isset && guard.is_none() && chain.guards.is_empty() {
                    return Err(self.error("ordinary method in isset outside nullsafe chain"));
                }
                receiver = self.method_call(receiver, name.as_bytes(), depth)?;
                last = AccessKind::Method;
            } else {
                let dst = self.slot()?;
                self.emit(I::PropertyGet { dst, object: receiver, name })?;
                receiver = dst;
                last = AccessKind::Property;
            }
            if let Some((pc, branch, named_receiver)) = guard {
                crate::memory::reserve(&mut chain.guards, 1, self.limits.instructions)
                    .map_err(|_| self.error("nullsafe chain capacity"))?;
                chain.guards.push(Guard { pc, branch, result: receiver, method, named_receiver });
            }
            if !chain.guards.is_empty() { chain.last = last; }
        }
        Ok((receiver, last))
    }

    pub(super) fn finish_nullsafe(&mut self, result: usize, chain: &mut Chain) -> Result<(), CompileError> {
        if chain.guards.is_empty() { return Ok(()); }
        // A null path writes the same fresh result register as the normal
        // terminal access. No sentinel enters PHP values or the heap.
        if self.vars.iter().any(|(_, slot)| *slot == result) {
            return Err(self.error("nullsafe result must be temporary"));
        }
        let end = self.emit(I::Jump { target: 0 })?;
        for guard in &chain.guards { self.patch(guard.branch)?; }
        self.emit(I::Const { dst: result, value: Value::Null })?;
        self.patch(end)?;
        chain.guards.clear();
        chain.last = AccessKind::Base;
        Ok(())
    }
}
