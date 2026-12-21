//! Linear suspended try/finally. The pending exception or return value lives
//! on the generator until the cleanup finishes, even if cleanup itself yields.
use super::*;

pub(super) fn suspended(body: &[Token<'_>]) -> Result<bool> {
    if !body.iter().any(|t| t.k == Try) {
        return Ok(false);
    }
    let map = pairs(body)?;
    for (i, t) in body.iter().enumerate() {
        if t.k == Try && token(body, i + 1) == Lb {
            let close = map[i + 1];
            if token(body, close + 1) == Finally
                && token(body, close + 2) == Lb
                && body[i + 2..map[close + 2]]
                    .iter()
                    .any(|t| word(t.k, b"yield"))
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

impl<'a> Code<'a> {
    // Emit linear states inside the active exception handler. Returning from
    // this generated method suspends the user frame without running cleanup.
    fn segment(&mut self, body: &[Token<'a>], state: &mut usize, index: &mut i64) -> Result<bool> {
        if body
            .iter()
            .any(|t| matches!(t.k, Lb | Rb | Try | Finally | Catch | Break | Continue))
        {
            return Err(fail());
        }
        if body.last().is_some_and(|t| t.k != Semi) {
            return Err(fail());
        }
        for s in body.split(|t| t.k == Semi).filter(|s| !s.is_empty()) {
            self.pos = s[0].pos;
            match s[0].k {
                Return => {
                    self.template(b"<?php $this->result=")?;
                    if s.len() == 1 {
                        self.emit(&[Null])?;
                    } else {
                        self.expression(&s[1..])?;
                    }
                    self.emit(&[Semi])?;
                    return Ok(true);
                }
                k if word(k, b"yield") && !word(token(s, 1), b"from") => {
                    self.suspend(state, &s[1..], index)?;
                    self.template(b"<?php if($this->__injected!==null){$error=$this->__injected;$this->__injected=null;throw $error;}")?;
                }
                _ => {
                    self.effect(s)?;
                    self.emit(&[Semi])?;
                    if s[0].k == Throw {
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }

    pub(super) fn protected_machine(&mut self, body: &[Token<'a>]) -> Result<()> {
        let map = pairs(body)?;
        let mut start = 0;
        let mut end = body.len();
        self.template(b"<?php if($this->pc<0){return;}")?;
        // A terminating completion in either arm precludes a second iteration.
        // Evaluate the initializer and guard exactly once, never the increment.
        let guarded = token(body, 0) == For && token(body, 1) == Lp;
        if guarded {
            let right = map[1];
            if token(body, right + 1) != Lb || map[right + 1] + 1 != end {
                return Err(fail());
            }
            let mut parts = body[2..right].split(|t| t.k == Semi);
            let init = parts.next().ok_or_else(fail)?;
            let cond = parts.next().ok_or_else(fail)?;
            let step = parts.next().ok_or_else(fail)?;
            if parts.next().is_some()
                || cond.is_empty()
                || !matches!(
                    step,
                    [] | [Token { k: Var(_), .. }, Token { k: Inc | Dec, .. }]
                )
            {
                return Err(fail());
            }
            // Errors from the initializer or condition precede the user try.
            self.state(0)?;
            self.expression(init)?;
            self.template(b"<?php ;if(!(")?;
            self.expression(cond)?;
            self.template(b"<?php )){$this->pc=-1;return;}}")?;
            start = right + 2;
            end -= 1;
        }
        if token(body, start) != Try || token(body, start + 1) != Lb {
            return Err(fail());
        }
        let protected_end = map[start + 1];
        if token(body, protected_end + 1) != Finally || token(body, protected_end + 2) != Lb {
            return Err(fail());
        }
        let cleanup_end = map[protected_end + 2];
        if cleanup_end >= end {
            return Err(fail());
        }
        self.emit(&[Try, Lb])?;
        self.state(0)?;
        let mut state = 0;
        let mut index = 0;
        let returning = self.segment(&body[start + 2..protected_end], &mut state, &mut index)?;
        // On normal completion (including return) and exceptional completion
        // join at the cleanup entry. Its resume states skip the protected arm.
        let entry = Num(*STATES.get(state).ok_or_else(fail)?);
        self.template(b"<?php } }catch(Throwable $caught){$this->__pending=$caught;$this->pc=")?;
        self.emit(&[entry, Semi, Rb, Try, Lb])?;
        self.state(state)?;
        let override_result = self.segment(
            &body[protected_end + 3..cleanup_end],
            &mut state,
            &mut index,
        )?;
        if guarded && !(returning || override_result) {
            return Err(fail());
        }
        if !override_result {
            self.template(b"<?php if($this->__pending!==null){throw $this->__pending;}")?;
            if !returning {
                self.segment(&body[cleanup_end + 1..end], &mut state, &mut index)?;
            }
        }
        self.template(b"<?php $this->__pending=null;$this->pc=-1;$this->position=null;$this->item=null;} }catch(Throwable $failure){$this->__pending=null;$this->pc=-2;$this->position=null;$this->item=null;$this->result=null;throw $failure;} } }")
    }
}
