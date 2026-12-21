//! Compile linear fiber callbacks with by-value captures into resumable methods.
//! Each suspension splits the callback. Locals live on the individual heap
//! object across calls, with no replay of preceding expressions.
use super::*;
struct Code<'a> {
    out: Vec<Token<'a>>,
    pos: usize,
}
impl<'a> Code<'a> {
    fn emit(&mut self, ks: &[K<'a>]) -> Result<()> {
        for &k in ks {
            add(&mut self.out, Token { k, pos: self.pos }, MAX)?
        }
        Ok(())
    }
    fn template(&mut self, s: &'static [u8]) -> Result<()> {
        for t in super::super::lex_mode(s, false, true)?.0 {
            if t.k != Eof {
                self.emit(&[if word(t.k, b"FiberError") {
                    Name(b"\0FiberError")
                } else {
                    t.k
                }])?
            }
        }
        Ok(())
    }
    fn expression(&mut self, s: &[Token<'a>]) -> Result<()> {
        let mut i = 0;
        while i < s.len() {
            let t = s[i];
            if let Var(v) = t.k {
                self.emit(&[Var(b"this"), Member, Name(v)])?
            } else if word(t.k, b"Fiber")
                && token(s, i + 1) == Scope
                && word(token(s, i + 2), b"getCurrent")
                && token(s, i + 3) == Lp
                && token(s, i + 4) == Rp
            {
                self.emit(&[Var(b"this")])?;
                i += 4;
            } else if matches!(
                t.k,
                Function
                    | Fn
                    | Lb
                    | Rb
                    | Return
                    | Try
                    | If
                    | While
                    | For
                    | Foreach
                    | Amp
                    | Interpolated(..)
                    | Static
                    | Use
            ) || word(t.k, b"Fiber")
            {
                return Err(fail());
            } else {
                add(&mut self.out, t, MAX)?
            }
            i += 1;
        }
        Ok(())
    }
    fn callback(
        &mut self,
        s: &[Token<'a>],
        result: Option<&'a [u8]>,
        captures: &[Token<'a>],
        bridge: bool,
    ) -> Result<()> {
        let mut fields = Vec::new();
        for t in s.iter().chain(captures) {
            if let Var(v) = t.k {
                if [
                    b"this".as_slice(),
                    b"initialized",
                    b"phase",
                    b"result",
                    b"pc",
                    b"GLOBALS",
                ]
                .contains(&v)
                    || v.starts_with(b"_")
                {
                    return Err(fail());
                }
                if !fields.contains(&v) {
                    add(&mut fields, v, 24)?;
                }
            }
        }
        self.template(
            br#"<?php final class Fiber {
    public static function getCurrent(){return null;}
    private $initialized=false;
    public function __construct("#,
        )?;
        if captures.is_empty() {
            self.template(b"<?php $callback=null")?;
        } else {
            extend(&mut self.out, captures)?;
        }
        self.template(
            br#"<?php ){
      if($this->initialized){throw new FiberError('Cannot call constructor twice');}
      $this->initialized=true;"#,
        )?;
        for t in captures {
            if let Var(v) = t.k {
                self.emit(&[Var(b"this"), Member, Name(v), Assign, Var(v), Semi])?;
            }
        }
        self.template(br#"<?php
    }
    private $phase=0;private $pc=0;private $result=null;
    public function isStarted(){return $this->phase!==0;}
    public function isTerminated(){return $this->phase>=3;}
    public function isRunning(){return $this->phase===1;}
    public function isSuspended(){return $this->phase===2;}
    public function getReturn(){
      if($this->phase===0){throw new FiberError('Cannot get fiber return value: The fiber has not been started');}
      if($this->phase===4){throw new FiberError('Cannot get fiber return value: The fiber threw an exception');}
      if($this->phase!==3){throw new FiberError('Cannot get fiber return value: The fiber has not returned');}
      return $this->result;
    }
    public function start(){
      if($this->phase!==0){throw new FiberError('Cannot start a fiber that has already been started');}
      return $this->advance(null,null);
    }
    public function resume($value=null){
      if($this->phase!==2){throw new FiberError('Cannot resume a fiber that is not suspended');}
      return $this->advance($value,null);
    }
    public function throw(Throwable $exception){
      if($this->phase!==2){throw new FiberError('Cannot resume a fiber that is not suspended');}
      return $this->advance(null,$exception);
    }
  "#)?;
        for &v in &fields {
            self.emit(&[Private, Var(v), Semi])?
        }
        let typed = result.filter(|ty| !ty.eq_ignore_ascii_case(b"void"));
        if let Some(ty) = typed {
            if !s.iter().any(|t| t.k == Return) {
                return Err(fail());
            }
            self.template(b"<?php private function verifyResult($value):")?;
            self.emit(&[Name(ty), Lb, Return, Var(b"value"), Semi, Rb])?;
        }
        self.template(b"<?php private function releaseLocals(){")?;
        for v in fields {
            self.emit(&[Var(b"this"), Member, Name(v), Assign, Null, Semi])?;
        }
        self.template(
            b"<?php }private function advance($input,$raised){$this->phase=1;try{if($this->pc===0){",
        )?;
        let mut state = 0;
        let map = pairs(s)?;
        let mut at = 0;
        while at < s.len() {
            if s[at].k == Semi {
                at += 1;
                continue;
            }
            // A protected suspend resumes at the injection point. Only a
            // single suspension in the try block is accepted here.
            let mut handler = None;
            let statement = if s[at].k == Try && token(s, at + 1) == Lb {
                let end = map[at + 1];
                if end < at + 4
                    || s[end - 1].k != Semi
                    || token(s, end + 1) != Catch
                    || token(s, end + 2) != Lp
                    || token(s, end + 6) != Lb
                    || !word(s[at + 2].k, b"Fiber")
                {
                    return Err(fail());
                }
                let Var(binding) = s[end + 4].k else {
                    return Err(fail());
                };
                let ty = name(s[end + 3].k)?;
                let finish = map[end + 6];
                handler = Some((ty, binding, &s[end + 7..finish]));
                let expr = &s[at + 2..end - 1];
                at = finish + 1;
                expr
            } else {
                let end = at
                    + s[at..]
                        .iter()
                        .position(|t| t.k == Semi)
                        .unwrap_or(s.len() - at);
                let expr = &s[at..end];
                at = end + 1;
                expr
            };
            // A generator may suspend this fiber while driving a delegate.
            // Save the callback location *before* next() so resume can finish
            // that same operation, without repeating earlier user effects.
            if bridge
                && handler.is_none()
                && statement.len() == 5
                && matches!(statement[0].k, Var(_))
                && statement[1].k == Member
                && word(statement[2].k, b"next")
                && statement[3].k == Lp
                && statement[4].k == Rp
            {
                state += 1;
                let point = Num(*[
                    b"0".as_slice(),
                    b"1",
                    b"2",
                    b"3",
                    b"4",
                    b"5",
                    b"6",
                    b"7",
                    b"8",
                ]
                .get(state)
                .ok_or_else(fail)?);
                self.template(b"<?php $this->pc=")?;
                self.emit(&[
                    point,
                    Semi,
                    Rb,
                    If,
                    Lp,
                    Var(b"this"),
                    Member,
                    Name(b"pc"),
                    Eq,
                    point,
                    Rp,
                    Lb,
                ])?;
                self.template(b"<?php $target=")?;
                self.expression(&statement[..1])?;
                self.template(
                    b"<?php ;if($target instanceof Generator){
                    $pause=$target->jahFiberNext($raised);
                    if($pause!==null){$this->phase=2;return $pause[0];}
                }else{$target->next();}",
                )?;
                continue;
            }
            let returning = statement[0].k == Return;
            let expr = if returning {
                &statement[1..]
            } else {
                statement
            };
            let mut resumed = false;
            let mut left = &expr[..0];
            if let Some(i) = expr
                .windows(3)
                .position(|w| word(w[0].k, b"Fiber") && w[1].k == Scope && word(w[2].k, b"suspend"))
            {
                if !(i == 0 || i == 2 && matches!(expr[0].k, Var(_)) && expr[1].k == Assign)
                    || token(expr, i + 3) != Lp
                    || pairs(expr)?[i + 3] != expr.len() - 1
                {
                    return Err(fail());
                }
                left = &expr[..i];
                self.template(b"<?php $sent=")?;
                if i + 5 == expr.len() {
                    self.emit(&[Null])?
                } else {
                    self.expression(&expr[i + 4..expr.len() - 1])?
                }
                state += 1;
                let id = *([
                    b"0".as_slice(),
                    b"1",
                    b"2",
                    b"3",
                    b"4",
                    b"5",
                    b"6",
                    b"7",
                    b"8",
                ]
                .get(state)
                .ok_or_else(fail)?);
                self.template(b"<?php ;$this->phase=2;$this->pc=")?;
                self.emit(&[
                    Num(id),
                    Semi,
                    Return,
                    Var(b"sent"),
                    Semi,
                    Rb,
                    If,
                    Lp,
                    Var(b"this"),
                    Member,
                    Name(b"pc"),
                    Eq,
                    Num(id),
                    Rp,
                    Lb,
                ])?;
                if let Some((ty, binding, handler)) = handler {
                    self.emit(&[Try, Lb])?;
                    self.template(b"<?php if($raised!==null){throw $raised;}")?;
                    self.emit(&[
                        Rb,
                        Catch,
                        Lp,
                        Name(ty),
                        Var(b"caught"),
                        Rp,
                        Lb,
                        Var(b"this"),
                        Member,
                        Name(binding),
                        Assign,
                        Var(b"caught"),
                        Semi,
                    ])?;
                    self.expression(handler)?;
                    self.emit(&[Rb])?;
                } else {
                    self.template(b"<?php if($raised!==null){throw $raised;}")?;
                }
                resumed = true;
            }
            if returning {
                if result.is_some() && typed.is_none() && !expr.is_empty() {
                    return Err(fail());
                }
                self.template(b"<?php $this->result=")?;
                if typed.is_some() {
                    self.emit(&[Var(b"this"), Member, Name(b"verifyResult"), Lp])?
                }
            }
            if resumed {
                self.expression(left)?;
                self.emit(&[Var(b"input")])?
            } else if expr.is_empty() {
                self.emit(&[Null])?
            } else {
                self.expression(expr)?
            }
            if returning && typed.is_some() {
                self.emit(&[Rp])?
            }
            self.emit(&[Semi])?;
            if returning {
                self.template(b"<?php $this->phase=3;$this->releaseLocals();return null;")?
            }
        }
        self.template(b"<?php }$this->phase=3;$this->releaseLocals();return null;}catch(Throwable $error){$this->phase=4;$this->releaseLocals();throw $error;}}}")
    }
}
pub(super) fn lower<'a>(ts: Vec<Token<'a>>) -> Result<Vec<Token<'a>>> {
    let Some(i) = ts
        .windows(2)
        .position(|w| w[0].k == New && word(w[1].k, b"Fiber"))
    else {
        if ts.windows(3).any(|w| {
            word(w[0].k, b"Fiber")
                && w[1].k == Scope
                && (word(w[2].k, b"suspend") || word(w[2].k, b"getCurrent"))
        }) && !ts
            .iter()
            .any(|t| matches!(t.k, Class | Namespace | Function | Fn))
        {
            let mut code = Code {
                out: Vec::new(),
                pos: 0,
            };
            code.template(b"<?php final class Fiber{public static function suspend($value=null){throw new FiberError('Cannot suspend outside of a fiber');}public static function getCurrent(){return null;}}")?;
            extend(&mut code.out, &ts)?;
            return Ok(code.out);
        }
        return Ok(ts);
    };
    let args = i + 4 + usize::from(token(&ts, i + 3) == Function && token(&ts, i + 4) == Amp);
    if ts.iter().any(|t| t.k == Namespace)
        || ts
            .windows(2)
            .any(|w| w[0].k == Class && word(w[1].k, b"Fiber"))
        || token(&ts, i + 2) != Lp
        || !matches!(token(&ts, i + 3), Fn | Function)
        || token(&ts, args) != Lp
        || token(&ts, args + 1) != Rp
    {
        return Err(fail());
    }
    let map = pairs(&ts)?;
    let end = map[i + 2];
    let mut j = args + 2;
    let mut captures = Vec::new();
    if ts[i + 3].k == Function && token(&ts, j) == Use && token(&ts, j + 1) == Lp {
        let close = map[j + 1];
        for group in ts[j + 2..close].split(|t| t.k == Comma) {
            let [v] = group else {
                return Err(fail());
            };
            if !matches!(v.k, Var(_)) || captures.iter().any(|t: &Token<'_>| t.k == v.k) {
                return Err(fail());
            }
            if !captures.is_empty() {
                add(
                    &mut captures,
                    Token {
                        k: Comma,
                        pos: v.pos,
                    },
                    MAX,
                )?;
            }
            add(&mut captures, *v, MAX)?;
        }
        j = close + 1;
    }
    let result = if token(&ts, j) == Colon {
        let ty = name(token(&ts, j + 1))?;
        j += 2;
        Some(ty)
    } else {
        None
    };
    if j >= end {
        return Err(fail());
    }
    let mut body = Vec::new();
    if ts[i + 3].k == Fn && ts[j].k == Arrow {
        if token(&ts, j + 1) != Throw {
            add(
                &mut body,
                Token {
                    k: Return,
                    pos: ts[j].pos,
                },
                MAX,
            )?;
        }
        if ts[j + 1..end].iter().any(|t| matches!(t.k, Var(_))) {
            return Err(fail());
        }
        extend(&mut body, &ts[j + 1..end])?;
    } else if ts[j].k == Lb && map[j] + 1 == end {
        extend(&mut body, &ts[j + 1..end - 1])?
    } else {
        return Err(fail());
    }
    if ts[end + 1..]
        .windows(2)
        .any(|w| w[0].k == New && word(w[1].k, b"Fiber"))
    {
        return Err(fail());
    }
    let mut code = Code {
        out: Vec::new(),
        pos: ts[i + 3].pos,
    };
    let bridge = ts.iter().any(|t| word(t.k, b"yield"))
        && ts.windows(3).enumerate().any(|(n, w)| {
            (n < i || n > end)
                && word(w[0].k, b"Fiber")
                && w[1].k == Scope
                && word(w[2].k, b"suspend")
        });
    if bridge && ts.iter().any(|t| word(t.k, b"jahFiberNext")) {
        return Err(fail());
    }
    code.callback(&body, result, &captures, bridge)?;
    extend(&mut code.out, &ts[..i + 3])?;
    extend(&mut code.out, &captures)?;
    extend(&mut code.out, &ts[end..])?;
    Ok(code.out)
}
