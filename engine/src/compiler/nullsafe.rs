//! Lower nullsafe reads to ordinary verified branches. A chain is not an
//! eagerly computed value until it reaches a consumer, including through
//! transparent parentheses. Arguments and offset keys are behind the guard.
use super::{CompileError, Parser, Token, K, I, Value};

pub(super) fn needs_request_context(tokens: &[Token<'_>]) -> bool {
    tokens.iter().any(|token| token.k == K::NullsafeMember)
        && tokens.iter().any(|token| token.k == K::Try)
}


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
            if self.php_diagnostics && self.linking && k==K::Scope && self.ts.get(self.at+1).is_some_and(|t|t.k==K::Class){
                let site=self.take().pos;
                self.take();
                let dst=self.slot()?;
                self.emit_at(I::TypeInspect{dst,src:receiver,op:crate::execution::TypeOperation::ClassOf},site,0)?;
                receiver=dst;
                last=AccessKind::Method;
                continue
            }
            if self.linking && !isset && matches!(k,K::Scope|K::Member) &&
                self.class_plans.iter().any(|c|c.methods.iter().any(|m|m.name.eq_ignore_ascii_case(b"__call")||m.name.eq_ignore_ascii_case(b"__callStatic"))) {
                let head=self.ts.get(self.at+1).map(|t|t.k);
                let brace=head==Some(K::Lb) && matches!(self.ts.get(self.at+2).map(|t|t.k),Some(K::Str(_,_)|K::Var(_))) && self.ts.get(self.at+3).is_some_and(|t|t.k==K::Rb);
                let dynamic=matches!(head,Some(K::Var(_)))||brace;
                if (dynamic || (k==K::Scope && matches!(head,Some(K::Name(_))))) &&
                    self.ts.get(self.at+if brace{4}else{2}).is_some_and(|t|t.k==K::Lp){
                    let pos=self.take().pos;
                    if k==K::Scope && self.in_method && receiver==0 {
                        receiver=self.static_call(b"static",depth+1,pos)?;
                    }else{
                        let owner=if k==K::Scope {
                            let dst=self.slot()?;
                            self.emit(I::Copy{dst,src:receiver})?;
                            let test=self.slot()?;
                            self.emit(I::TypeInspect{dst:test,src:receiver,op:crate::execution::TypeOperation::IsObject})?;
                            let skip=self.emit(I::JumpIfFalse{src:test,target:0})?;
                            self.emit_at(I::GetClass{dst,src:receiver},pos,1)?;
                            self.patch(skip)?;
                            dst
                        }else{receiver};
                        let callback=self.slot()?;
                        self.emit(I::ArrayNew{dst:callback})?;
                        self.emit(I::ArraySet{array:callback,key:None,src:owner})?;
                        let key=if dynamic{
                            if brace{self.take();}
                            let t=self.take();
                            let slot=match t.k{
                                K::Var(name)=>self.variable(name)?,
                                K::Str(raw,kind)=>self.constant(Value::Bytes(super::string_literal::decode(raw,kind,self.limits.string_bytes,t.pos)?))?,
                                _=>return Err(self.error("expected method name"))
                            };
                            if brace{self.expect(K::Rb)?;}
                            slot
                        }else{
                            let name=self.property_name()?;
                            self.constant(Value::Bytes(name))?
                        };
                        self.emit(I::ArraySet{array:callback,key:None,src:key})?;
                        let dst=self.dynamic_function_call(callback,depth+1,pos)?;
                        self.emit(I::Clear{slot:callback})?;
                        if owner!=receiver{self.emit(I::Clear{slot:owner})?;}
                        receiver=dst;
                    }
                    last=AccessKind::Method;
                    if !chain.guards.is_empty(){chain.last=last;}
                    continue;
                }
            }
            if !matches!(k, K::Member | K::NullsafeMember) { break; }
            let site = self.take().pos;
            let computed=self.php_diagnostics && matches!(self.cur().k,K::Var(_)|K::Lb);
            // Keep the pre-existing receiver invariant of instance bodies.
            // $this cannot be null; testing it would expose a reserved slot.
            let this_receiver = self.in_method && receiver == 0;
            let guard = if k == K::NullsafeMember && !this_receiver {
                let test = self.slot()?;
                let pc = self.emit_at(I::NullsafeCheck { dst: test, src: receiver }, site, 0)?;
                let branch = self.emit(I::JumpIfFalse { src: test, target: 0 })?;
                Some((pc, branch, self.vars.iter().any(|(_,slot)| *slot == receiver)))
            } else { None };
            let method;
            if computed{
                let object=self.slot()?;
                self.emit(I::Copy{dst:object,src:receiver})?;
                let key=if self.eat(K::Lb){
                    let src=self.expr(0,depth+1)?;
                    self.expect(K::Rb)?;
                    src
                }else{self.named_slot()?};
                method=self.cur().k==K::Lp;
                if method{
                    if isset && guard.is_none() && chain.guards.is_empty() {
                        return Err(self.error("ordinary method in isset outside nullsafe chain"));
                    }
                    let callback=self.slot()?;
                    self.emit(I::ArrayNew{dst:callback})?;
                    self.emit(I::ArraySet{array:callback,key:None,src:object})?;
                    self.emit(I::ArraySet{array:callback,key:None,src:key})?;
                    receiver=self.dynamic_function_call(callback,depth+1,site)?;
                    last=AccessKind::Method;
                }else{
                    receiver=self.slot()?;
                    self.emit_at(I::ComputedRead{dst:receiver,object,key,quiet:None},site,0)?;
                    last=AccessKind::Property;
                }
            }else{
            let name=self.property_name()?;
            method=self.cur().k==K::Lp;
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
