//! Lower bounded generators to resumable objects. Only advance() runs
//! user statements. A suspended iterator owns its fields in the ordinary heap.
use super::*;
const IDS: [&[u8]; 8] = [
    b"JahGenerator0",
    b"JahGenerator1",
    b"JahGenerator2",
    b"JahGenerator3",
    b"JahGenerator4",
    b"JahGenerator5",
    b"JahGenerator6",
    b"JahGenerator7",
];
const STATES: [&[u8]; 17] = [
    b"0", b"1", b"2", b"3", b"4", b"5", b"6", b"7", b"8", b"9", b"10", b"11", b"12", b"13", b"14",
    b"15", b"16",
];
struct Code<'a> {
    v: Vec<Token<'a>>,
    pos: usize,
}
impl<'a> Code<'a> {
    fn emit(&mut self, ks: &[K<'a>]) -> Result<()> {
        for &k in ks {
            add(&mut self.v, Token { k, pos: self.pos }, MAX)?
        }
        Ok(())
    }
    fn template(&mut self, s: &'static [u8]) -> Result<()> {
        let (ts, _) = super::super::lex_mode(s, false, true)?;
        for t in ts {
            if t.k != Eof {
                self.emit(&[t.k])?
            }
        }
        Ok(())
    }
    fn expression(&mut self, ts: &[Token<'a>]) -> Result<()> {
        // A non-capturing closure has its own lexical scope.
        if matches!(token(ts, 0), Function) && !ts.iter().any(|t| matches!(t.k, Var(_) | Use)) {
            return extend(&mut self.v, ts);
        }
        for &t in ts {
            if let Var(n) = t.k {
                self.emit(&[Var(b"this"), Member, Name(n)])?
            } else if word(t.k, b"yield")
                || matches!(
                    t.k,
                    Interpolated(..)
                        | Use
                        | Static
                        | Function
                        | Fn
                        | For
                        | While
                        | If
                        | Switch
                        | Foreach
                        | Try
                        | Lb
                        | Rb
                        | Return
                        | Amp
                )
            {
                return Err(fail());
            } else {
                add(&mut self.v, t, MAX)?
            }
        }
        Ok(())
    }
    fn state(&mut self, n: usize) -> Result<()> {
        self.emit(&[
            If,
            Lp,
            Var(b"this"),
            Member,
            Name(b"pc"),
            Eq,
            Num(STATES[n]),
            Rp,
            Lb,
        ])
    }
    fn suspend(&mut self, n: &mut usize, expr: &[Token<'a>], index: &mut i64) -> Result<()> {
        *n += 1;
        let pc = *STATES.get(*n).ok_or_else(fail)?;
        let mut value = expr;
        self.emit(&[Var(b"this"), Member, Name(b"position"), Assign])?;
        let mut depth = 0usize;
        let arrow = expr.iter().position(|t| {
            match t.k {
                Lp | Ls | Lb => depth += 1,
                Rp | Rs | Rb => depth = depth.saturating_sub(1),
                _ => {}
            }
            depth == 0 && t.k == Arrow
        });
        if let Some(i) = arrow {
            if matches!(token(expr, 0), Ls | Array | New) {
                self.expression(&expr[..i])?;
                self.emit(&[Semi])?;
            } else {
                let [key] = &expr[..i] else {
                    return Err(fail());
                };
                match key.k {
                    Num(s) if s == b"0" || !s.starts_with(b"0") => {
                        let k = std::str::from_utf8(s)
                            .ok()
                            .and_then(|s| s.parse::<i64>().ok())
                            .ok_or_else(fail)?;
                        *index = (*index).max(k.checked_add(1).ok_or_else(fail)?);
                        self.emit(&[key.k, Semi])?;
                        self.emit(&[
                            If,
                            Lp,
                            Var(b"this"),
                            Member,
                            Name(b"position"),
                            GreaterEq,
                            Var(b"this"),
                            Member,
                            Name(b"counter"),
                            Rp,
                            Lb,
                            Var(b"this"),
                            Member,
                            Name(b"counter"),
                            Assign,
                            key.k,
                            Add,
                            Num(b"1"),
                            Semi,
                            Rb,
                        ])?;
                    }
                    Str(..) => self.emit(&[key.k, Semi])?,
                    Var(_) => {
                        self.expression(&expr[..i])?;
                        self.template(b"<?php ;if(is_int($this->position)&&$this->position>=$this->counter){$this->counter=$this->position+1;}")?;
                    }
                    _ => return Err(fail()),
                }
            }
            value = &expr[i + 1..];
            if value.is_empty() {
                return Err(fail());
            }
        } else {
            *index = index.checked_add(1).ok_or_else(fail)?;
            self.emit(&[
                Var(b"this"),
                Member,
                Name(b"counter"),
                Semi,
                Var(b"this"),
                Member,
                Name(b"counter"),
                Assign,
                Var(b"this"),
                Member,
                Name(b"counter"),
                Add,
                Num(b"1"),
                Semi,
            ])?;
        }
        self.emit(&[Var(b"this"), Member, Name(b"item"), Assign])?;
        if value.is_empty() {
            self.emit(&[Null])?
        } else {
            self.expression(value)?
        }
        self.emit(&[
            Semi,
            Var(b"this"),
            Member,
            Name(b"pc"),
            Assign,
            Num(pc),
            Semi,
            Return,
            Semi,
            Rb,
        ])?;
        self.state(*n)
    }
    // A terminal loop has two suspension states: first yield (rewindable)
    // and later yields. The increment runs only on resumption.
    fn terminal_loop(&mut self, body: &[Token<'a>]) -> Result<()> {
        let map = pairs(body)?;
        let start = body
            .iter()
            .position(|t| matches!(t.k, For | While))
            .ok_or_else(fail)?;
        if token(body, start + 1) != Lp || (start > 0 && body[start - 1].k != Semi) {
            return Err(fail());
        }
        let end = map[start + 1];
        if token(body, end + 1) != Lb || map[end + 1] + 1 != body.len() {
            return Err(fail());
        }
        let header = &body[start + 2..end];
        let (init, cond, step) = if body[start].k == For {
            let mut parts = header.split(|t| t.k == Semi);
            let parts3 = (
                parts.next().ok_or_else(fail)?,
                parts.next().ok_or_else(fail)?,
                parts.next().ok_or_else(fail)?,
            );
            if parts.next().is_some() {
                return Err(fail());
            }
            parts3
        } else {
            (&body[..0], header, &body[..0])
        };
        let stmt = &body[end + 2..body.len() - 1];
        if stmt.last().is_none_or(|t| t.k != Semi) || cond.is_empty() {
            return Err(fail());
        }
        let stmt = &stmt[..stmt.len() - 1];
        let y = stmt
            .iter()
            .position(|t| word(t.k, b"yield"))
            .ok_or_else(fail)?;
        let receive = y == 2
            && matches!(stmt[0].k, Name(_))
            && stmt[1].k == Lp
            && token(stmt, 3) == Rp
            && stmt.len() == 4;
        if (!receive && (y != 0 || !cond.iter().any(|t| matches!(t.k, Var(_)))))
            || stmt.iter().any(|t| matches!(t.k, Semi | Arrow))
        {
            return Err(fail());
        }
        self.state(0)?;
        self.expression(&body[..start])?;
        self.expression(init)?;
        self.template(b"<?php ;}else{if($this->pc<0){return;}")?;
        if receive {
            self.emit(&[stmt[0].k, Lp, Var(b"sent"), Rp, Semi])?
        }
        if !step.is_empty() {
            if let [Token { k: Var(v), .. }, Token {
                k: op @ (Inc | Dec),
                ..
            }] = step
            {
                self.emit(&[
                    Var(b"this"),
                    Member,
                    Name(v),
                    Assign,
                    Var(b"this"),
                    Member,
                    Name(v),
                    if *op == Inc { Add } else { Sub },
                    Num(b"1"),
                ])?;
            } else {
                self.expression(step)?
            }
            self.emit(&[Semi])?;
        }
        self.emit(&[Rb, If, Lp])?;
        self.expression(cond)?;
        self.template(
            b"<?php ){$this->position=$this->counter;$this->counter=$this->counter+1;$this->item=",
        )?;
        if receive || stmt.len() == 1 {
            self.emit(&[Null])?
        } else {
            self.expression(&stmt[1..])?
        }
        self.template(b"<?php ;if($this->pc===0){$this->pc=1;}else{$this->pc=2;}return;}$this->pc=-1;$this->position=null;$this->item=null;}}")
    }
    fn machine(&mut self, id: &'a [u8], params: &[Token<'a>], body: &[Token<'a>]) -> Result<()> {
        let mut fields = Vec::new();
        for t in params.iter().chain(body) {
            if let Var(name) = t.k {
                if [
                    b"this".as_slice(),
                    b"counter",
                    b"pc",
                    b"item",
                    b"position",
                    b"result",
                    b"delegate",
                    b"offset",
                    b"resumed",
                ]
                .contains(&name)
                {
                    return Err(fail());
                }
                if !fields.contains(&name) {
                    add(&mut fields, name, 24)?
                }
            }
        }
        self.emit(&[Class, Name(id), Lb])?;
        self.template(b"<?php private $pc=0;private $counter=0;private $position;private $item;private $result;")?;
        let delegates = body
            .windows(2)
            .any(|w| word(w[0].k, b"yield") && word(w[1].k, b"from"));
        if delegates {
            self.template(b"<?php private $delegate;private $offset;private $resumed=false;")?;
        }
        for v in fields {
            self.emit(&[Private, Var(v), Semi])?
        }
        self.emit(&[Public, Function, Name(b"__construct"), Lp])?;
        extend(&mut self.v, params)?;
        self.emit(&[Rp, Lb])?;
        for t in params {
            if let Var(name) = t.k {
                self.emit(&[Var(b"this"), Member, Name(name), Assign, Var(name), Semi])?
            }
        }
        self.emit(&[Rb])?;
        if delegates {
            self.template(b"<?php public function rewind(){if($this->resumed || $this->pc<0){throw new Exception('Cannot rewind a generator that was already run');}$this->prime();}")?;
        } else {
            self.template(b"<?php public function rewind(){if($this->pc>1||$this->pc<0){throw new Exception('Cannot rewind a generator that was already run');}$this->prime();}")?;
        }
        self.template(
            b"<?php
      private function prime(){if($this->pc===0){$this->advance(null);}}
      public function valid(){$this->prime();return $this->pc>0;}
      public function current(){$this->prime();return $this->item;}
      public function key(){$this->prime();return $this->position;}
      public function next(){$this->prime();$this->advance(null);}
      public function throw(Throwable $exception){$this->prime();$this->pc=-2;$this->position=null;$this->item=null;throw $exception;}
      public function send($sent){$this->prime();$this->advance($sent);return $this->item;}
      public function getReturn(){$this->prime();if($this->pc!==-1){throw new Exception(\"Cannot get return value of a generator that hasn't returned\");}return $this->result;}
      private function advance($sent){",
        )?;
        if delegates {
            self.template(b"<?php if($this->pc>0){$this->resumed=true;}")?;
        }
        if body.iter().any(|t| matches!(t.k, For | While)) {
            return self.terminal_loop(body);
        }
        let mut n = 0;
        let mut index = 0;
        self.state(n)?;
        let mut start = 0;
        for (end, t) in body.iter().enumerate() {
            if t.k != Semi {
                continue;
            }
            let s = &body[start..end];
            start = end + 1;
            if s.is_empty() {
                continue;
            }
            self.pos = s[0].pos;
            if let Some(y) = s.iter().position(|t| word(t.k, b"yield")) {
                if word(token(s, y + 1), b"from") {
                    let target = &s[y + 2..];
                    if target.is_empty()
                        || y != 0
                            && !(y == 2 && matches!(s[0].k, Var(_)) && s[1].k == Assign
                                || y == 1 && s[0].k == Return)
                    {
                        return Err(fail());
                    }
                    if let Var(v) = target[0].k {
                        if !params
                            .iter()
                            .chain(&body[..end - s.len()])
                            .any(|t| t.k == Var(v))
                        {
                            return Err(fail());
                        }
                    }
                    // A terminal list of scalar constants needs no table or
                    // iterator. Each suspension still runs at its own resume.
                    if n == 0
                        && end + 1 == body.len()
                        && y == 0
                        && token(target, 0) == Ls
                        && target.last().is_some_and(|t| t.k == Rs)
                        && target[1..target.len() - 1]
                            .split(|t| t.k == Comma)
                            .all(|part| {
                                matches!(
                                    part,
                                    [Token {
                                        k: Str(..) | Num(_) | Null | True | False,
                                        ..
                                    }]
                                )
                            })
                    {
                        for part in target[1..target.len() - 1].split(|t| t.k == Comma) {
                            self.suspend(&mut n, part, &mut index)?;
                        }
                        continue;
                    }
                    // Keep the delegate alive across calls. Array keys belong
                    // to the delegate and do not increment our own counter.
                    n += 1;
                    let pc = *STATES.get(n).ok_or_else(fail)?;
                    self.template(b"<?php $this->delegate=")?;
                    // A fresh, unaliased ArrayIterator over an array has
                    // exactly the insertion order and keys of that table.
                    let owner = if token(target, 1) == NamespaceSeparator {
                        2
                    } else {
                        1
                    };
                    if token(target, 0) == New
                        && word(token(target, owner), b"ArrayIterator")
                        && token(target, owner + 1) == Lp
                        && token(target, owner + 2) == Ls
                        && matches!(target.last().map(|t| t.k), Some(Rp))
                        && pairs(target)?[owner + 2] + 2 == target.len()
                    {
                        self.expression(&target[owner + 2..target.len() - 1])?;
                    } else {
                        self.expression(target)?;
                    }
                    self.template(b"<?php ;$this->offset=0;$this->pc=")?;
                    self.emit(&[Num(pc), Semi, Rb])?;
                    self.state(n)?;
                    self.template(b"<?php
                        $inner=$this->delegate;
                        $offset=$this->offset;
                        $answer=null;
                        if(is_array($inner)){
                            $idx=0;
                            foreach($inner as $k=>$v){
                                if($idx===$offset){
                                    $this->position=$k;
                                    $this->item=$v;
                                    $this->offset=$idx+1;
                                    return;
                                }
                                $idx=$idx+1;
                            }
                        }else{
                            if(!($inner instanceof Generator)){
                                $this->pc=-2;
                                throw new Error('Can use \"yield from\" only with arrays and Traversables');
                            }
                            if($offset>0){
                                if($sent===null){$inner->next();}else{$inner->send($sent);}
                            }
                            if($inner->valid()){
                                $this->position=$inner->key();
                                $this->item=$inner->current();
                                $this->offset=1;
                                return;
                            }
                            $answer=$inner->getReturn();
                        }
                        $this->delegate=null;")?;
                    if y == 2 {
                        self.expression(&s[..2])?;
                        self.emit(&[Var(b"answer"), Semi])?;
                    } else if y == 1 {
                        self.template(b"<?php $this->result=$answer;")?;
                        start = body.len();
                        break;
                    }
                } else if y == 0 && word(token(s, 1), b"yield") {
                    self.suspend(&mut n, &s[2..], &mut index)?;
                    self.template(b"<?php $this->item=$sent;$this->position=$this->counter;$this->counter=$this->counter+1;$this->pc=")?;
                    n += 1;
                    self.emit(&[
                        Num(*STATES.get(n).ok_or_else(fail)?),
                        Semi,
                        Return,
                        Semi,
                        Rb,
                    ])?;
                    self.state(n)?;
                } else if y == 1 && s[0].k == Return {
                    self.suspend(&mut n, &s[2..], &mut index)?;
                    self.template(b"<?php $this->result=$sent;")?;
                    start = body.len();
                    break;
                } else if y == 0 {
                    self.suspend(&mut n, &s[1..], &mut index)?
                } else if y == 2 && matches!(s[0].k, Var(_)) && s[1].k == Assign {
                    self.suspend(&mut n, &s[3..], &mut index)?;
                    self.expression(&s[..2])?;
                    self.emit(&[Var(b"sent"), Semi])?
                } else if matches!(s[y - 1].k, Lp | Comma)
                    && token(s, y + 1) == Rp
                    && s[..y].iter().all(|t| {
                        matches!(
                            t.k,
                            Name(_)
                                | Lp
                                | Comma
                                | Str(..)
                                | Num(_)
                                | Var(_)
                                | True
                                | False
                                | Null
                                | Colon
                        )
                    })
                {
                    self.suspend(&mut n, &[], &mut index)?;
                    self.expression(&s[..y])?;
                    self.emit(&[Var(b"sent")])?;
                    self.expression(&s[y + 1..])?;
                    self.emit(&[Semi])?
                } else {
                    return Err(fail());
                }
            } else if s[0].k == Return {
                if s.len() > 1 {
                    self.emit(&[Var(b"this"), Member, Name(b"result"), Assign])?;
                    self.expression(&s[1..])?;
                    self.emit(&[Semi])?
                }
                start = body.len();
                break;
            } else {
                if s[0].k == Throw {
                    self.template(b"<?php $this->pc=-2;$this->position=null;$this->item=null;")?;
                }
                self.expression(s)?;
                self.emit(&[Semi])?
            }
        }
        if start != body.len() {
            return Err(fail());
        }
        self.template(b"<?php $this->pc=-1;$this->position=null;$this->item=null;}}}")?;
        Ok(())
    }
}
pub(in crate::compiler::link) fn lower<'a>(
    ts: Vec<Token<'a>>,
    types: &mut Vec<(&'a [u8], &'a [u8])>,
) -> Result<Vec<Token<'a>>> {
    if !ts.iter().any(|t| word(t.k, b"yield")) {
        return Ok(ts);
    }
    if ts
        .iter()
        .any(|t| matches!(t.k, Namespace | Interface) || IDS.iter().any(|id| word(t.k, id)))
    {
        return Err(fail());
    }
    let map = pairs(&ts)?;
    let mut out = Code {
        v: Vec::new(),
        pos: 0,
    };
    let mut machines = Code {
        v: Vec::new(),
        pos: 0,
    };
    let mut i = 0;
    while i < ts.len() {
        let t = ts[i];
        out.pos = t.pos;
        let closure = token(&ts, i + 1) == Lp;
        let left = i + if closure { 1 } else { 2 };
        if t.k == Function
            && (closure || matches!(token(&ts, i + 1), Name(_)))
            && token(&ts, left) == Lp
        {
            let right = map[left];
            let mut open = right + 1;
            if token(&ts, open) == Colon {
                open += 1;
                if token(&ts, open) == NamespaceSeparator {
                    open += 1
                }
                if ![
                    b"Iterator".as_slice(),
                    b"Generator",
                    b"Traversable",
                    b"iterable",
                ]
                .iter()
                .any(|n| word(token(&ts, open), n))
                {
                    return Err(fail());
                }
                open += 1;
            }
            if token(&ts, open) != Lb {
                return Err(fail());
            }
            let close = map[open];
            let body = &ts[open + 1..close];
            if body.iter().any(|t| word(t.k, b"yield")) {
                let mut args = Vec::new();
                if right > left + 1 {
                    for arg in ts[left + 1..right].split(|t| t.k == Comma) {
                        let v = match arg {
                            [v]
                            | [Token {
                                k: Name(_) | Array, ..
                            }, v]
                                if matches!(v.k, Var(_)) =>
                            {
                                *v
                            }
                            _ => return Err(fail()),
                        };
                        if !args.is_empty() {
                            add(
                                &mut args,
                                Token {
                                    k: Comma,
                                    pos: v.pos,
                                },
                                64,
                            )?
                        }
                        add(&mut args, v, 64)?;
                    }
                }
                let params = &args[..];
                let id = *IDS.get(types.len()).ok_or_else(fail)?;
                let label = if closure {
                    b"{closure}".as_slice()
                } else {
                    name(ts[i + 1].k)?
                };
                add(types, (id, label), IDS.len())?;
                machines.pos = t.pos;
                // A generator is resumed in a different VM frame. Capture
                // positional arguments while the original frame is active.
                let inspect = body
                    .windows(3)
                    .any(|w| word(w[0].k, b"func_get_args") && w[1].k == Lp && w[2].k == Rp);
                if inspect {
                    if !params.is_empty()
                        || body.iter().any(|t| t.k == Var(b"__jahCapturedArguments"))
                    {
                        return Err(fail());
                    }
                    let mut adjusted = Vec::new();
                    let mut j = 0;
                    while j < body.len() {
                        if word(body[j].k, b"func_get_args")
                            && token(body, j + 1) == Lp
                            && token(body, j + 2) == Rp
                            && (j == 0 || !matches!(body[j - 1].k, Member | Scope))
                        {
                            add(
                                &mut adjusted,
                                Token {
                                    k: Var(b"__jahCapturedArguments"),
                                    pos: body[j].pos,
                                },
                                MAX,
                            )?;
                            j += 3;
                        } else {
                            add(&mut adjusted, body[j], MAX)?;
                            j += 1;
                        }
                    }
                    let field = Token {
                        k: Var(b"__jahCapturedArguments"),
                        pos: t.pos,
                    };
                    machines.machine(id, &[field], &adjusted)?;
                    extend(&mut out.v, &ts[i..right])?;
                    out.emit(&[
                        Ellipsis,
                        Var(b"\0extra"),
                        Rp,
                        Lb,
                        Return,
                        New,
                        Name(id),
                        Lp,
                        Name(b"func_get_args"),
                        Lp,
                        Rp,
                    ])?;
                } else {
                    machines.machine(id, params, body)?;
                    extend(&mut out.v, &ts[i..=right])?;
                    out.emit(&[Lb, Return, New, Name(id), Lp])?;
                    extend(&mut out.v, params)?;
                }
                out.emit(&[Rp, Semi, Rb])?;
                i = close + 1;
                continue;
            }
        }
        if word(t.k, b"yield") {
            return Err(fail());
        }
        add(&mut out.v, t, MAX)?;
        i += 1;
    }
    if types.is_empty() {
        return Err(fail());
    }
    extend(&mut machines.v, &out.v)?;
    iteration(machines.v)
}
fn iteration<'a>(ts: Vec<Token<'a>>) -> Result<Vec<Token<'a>>> {
    let map = pairs(&ts)?;
    let mut o = Code {
        v: Vec::new(),
        pos: 0,
    };
    let mut i = 0;
    while i < ts.len() {
        if ts[i].k != Foreach || token(&ts, i + 1) != Lp || matches!(token(&ts, i + 2), Ls | Array)
        {
            add(&mut o.v, ts[i], MAX)?;
            i += 1;
            continue;
        }
        let end = map[i + 1];
        if token(&ts, i + 2) == Var(b"inner") && ts[i].pos == ts[i + 2].pos {
            add(&mut o.v, ts[i], MAX)?;
            i += 1;
            continue;
        }
        let a = (i + 2..end).find(|&j| ts[j].k == As).ok_or_else(fail)?;
        let input = &ts[i + 2..a];
        if input.is_empty() || !matches!(input[0].k, Name(_) | Var(_)) {
            return Err(fail());
        }
        let (key, value) = match &ts[a + 1..end] {
            [Token { k: Var(v), .. }] => (None, *v),
            [Token { k: Var(k), .. }, Token { k: Arrow, .. }, Token { k: Var(v), .. }] => {
                (Some(*k), *v)
            }
            _ => return Err(fail()),
        };
        let block = token(&ts, end + 1) == Lb;
        let begin = end + 1 + usize::from(block);
        let stop = if block {
            map[end + 1]
        } else {
            let mut j = begin;
            while j < ts.len() && ts[j].k != Semi {
                if matches!(ts[j].k, Lb | Rb | If | For | While | Foreach) {
                    return Err(fail());
                }
                j += 1;
            }
            if j == ts.len() {
                return Err(fail());
            }
            j
        };
        if ts[begin..stop].iter().any(|t| t.k == Foreach) {
            return Err(fail());
        }
        let iter = Var(b"\0iterator");
        o.pos = ts[i].pos;
        o.emit(&[For, Lp, iter, Assign])?;
        extend(&mut o.v, input)?;
        o.emit(&[
            Comma,
            iter,
            Member,
            Name(b"rewind"),
            Lp,
            Rp,
            Semi,
            iter,
            Member,
            Name(b"valid"),
            Lp,
            Rp,
            Semi,
            iter,
            Member,
            Name(b"next"),
            Lp,
            Rp,
            Rp,
            Lb,
        ])?;
        if let Some(k) = key {
            o.emit(&[Var(k), Assign, iter, Member, Name(b"key"), Lp, Rp, Semi])?
        }
        o.emit(&[
            Var(value),
            Assign,
            iter,
            Member,
            Name(b"current"),
            Lp,
            Rp,
            Semi,
        ])?;
        extend(&mut o.v, &ts[begin..=stop])?;
        if !block {
            o.emit(&[Rb])?;
        }
        o.emit(&[Unset, Lp, iter, Rp, Semi])?;
        i = stop + 1
    }
    Ok(o.v)
}
