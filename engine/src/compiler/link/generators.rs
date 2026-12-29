//! Lower bounded generators to resumable objects. Only advance() runs
//! user statements. A suspended iterator owns its fields in the ordinary heap.
use super::*;
mod protected;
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
// A semi-reserved member name must not turn a declaration or its
// enclosing method into a generator.
fn yield_at(ts: &[Token<'_>], i: usize) -> bool {
    word(token(ts, i), b"yield")
        && !matches!(
            token(ts, i.wrapping_sub(1)),
            Member | NullsafeMember | Scope | Function | ConstKeyword
        )
        && !(i >= 2 && ts[i - 1].k == Amp && ts[i - 2].k == Function)
}

fn has_yield(ts: &[Token<'_>]) -> bool {
    (0..ts.len()).any(|i| yield_at(ts, i))
}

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
    // A cursor builtin mutates a local array slot. Use an ordinary local
    // for the operation and publish the cursor to the suspended field.
    fn cursor_effect(&mut self, statement: &[Token<'a>]) -> Result<bool> {
        let [Token { k: Name(op), .. }, Token { k: Lp, .. }, Token { k: Var(field), .. }, Token { k: Rp, .. }] =
            statement
        else {
            return Ok(false);
        };
        if ![b"end".as_slice(), b"reset", b"next", b"prev"]
            .iter()
            .any(|n| op.eq_ignore_ascii_case(n))
        {
            return Ok(false);
        }
        let scratch = Var(b"__jahCursor");
        self.emit(&[scratch, Assign, Var(b"this"), Member, Name(field), Semi])?;
        self.emit(&[Name(op), Lp, scratch, Rp, Semi])?;
        self.emit(&[
            Var(b"this"),
            Member,
            Name(field),
            Assign,
            scratch,
            Semi,
            Unset,
            Lp,
            scratch,
            Rp,
        ])?;
        Ok(true)
    }

    // Snapshot the right-hand side before writing any destination. This
    // lowering accepts positional variables and a same-arity list literal.
    fn flat_destructure(&mut self, statement: &[Token<'a>]) -> Result<bool> {
        let open = match (token(statement, 0), token(statement, 1)) {
            (List, Lp) => 1,
            (Ls, _) => 0,
            _ => return Ok(false),
        };
        let map = pairs(statement)?;
        let end = map[open];
        if token(statement, end + 1) != Assign {
            return Ok(false);
        }
        let rhs = end + 2;
        if token(statement, rhs) != Ls || map[rhs] + 1 != statement.len() {
            return Err(fail());
        }
        let mut fields = Vec::new();
        for pattern in statement[open + 1..end].split(|t| t.k == Comma) {
            let [Token { k: Var(field), .. }] = pattern else {
                return Err(fail());
            };
            add(&mut fields, *field, STATES.len())?;
        }
        let mut at = rhs + 1;
        for _ in &fields {
            let start = at;
            while at < map[rhs] && token(statement, at) != Comma {
                at = match statement[at].k {
                    Arrow | Ellipsis => return Err(fail()),
                    Lp | Ls => map[at] + 1,
                    _ => at + 1,
                };
            }
            if start == at {
                return Err(fail());
            }
            at += usize::from(at < map[rhs]);
        }
        if at != map[rhs] {
            return Err(fail());
        }
        let scratch = Var(b"__jahList");
        self.emit(&[scratch, Assign])?;
        self.expression(&statement[rhs..])?;
        for (index, field) in fields.iter().enumerate() {
            self.emit(&[
                Semi,
                Var(b"this"),
                Member,
                Name(field),
                Assign,
                scratch,
                Ls,
                Num(STATES[index]),
                Rs,
            ])?;
        }
        self.emit(&[Semi, Unset, Lp, scratch, Rp])?;
        Ok(true)
    }

    fn straight_effects(&mut self, body: &[Token<'a>]) -> Result<()> {
        let map = pairs(body)?;
        let mut at = 0;
        while at < body.len() {
            let mut end = at;
            while end < body.len() && body[end].k != Semi {
                end = match body[end].k {
                    Lp | Ls => map[end] + 1,
                    _ => end + 1,
                };
            }
            self.effect(&body[at..end])?;
            if end < body.len() {
                self.emit(&[Semi])?;
            }
            at = end + 1;
        }
        Ok(())
    }

    fn effect(&mut self, statement: &[Token<'a>]) -> Result<()> {
        if !self.cursor_effect(statement)? && !self.flat_destructure(statement)? {
            self.expression(statement)?;
        }
        Ok(())
    }

    fn expression(&mut self, ts: &[Token<'a>]) -> Result<()> {
        // A non-capturing closure has its own lexical scope.
        if matches!(token(ts, 0), Function) && !ts.iter().any(|t| matches!(t.k, Var(_) | Use)) {
            return extend(&mut self.v, ts);
        }
        for (pos, &t) in ts.iter().enumerate() {
            if let Var(n) = t.k {
                let invoke = token(ts, pos + 1) == Lp;
                if invoke {
                    self.emit(&[Lp])?;
                }
                self.emit(&[Var(b"this"), Member, Name(n)])?;
                if invoke {
                    self.emit(&[Rp])?;
                }
            } else if yield_at(ts, pos)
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
        self.yield_value(expr, index)?;
        self.emit(&[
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
    fn yield_value(&mut self, expr: &[Token<'a>], index: &mut i64) -> Result<()> {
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
            if i != 1
                || matches!(token(expr, 0), Ls | Array | New | True | False | Null)
                || matches!(token(expr,0),Num(x) if x.iter().any(|b| matches!(b,b'.'|b'e'|b'E'))&&!x.starts_with(b"0x")&&!x.starts_with(b"0X"))
            {
                self.expression(&expr[..i])?;
                self.template(b"<?php ;if(is_int($this->position)&&$this->position>=$this->counter){$this->counter=$this->position+1;}")?;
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
                    _ => {
                        self.expression(&expr[..i])?;
                        self.template(b"<?php ;if(is_int($this->position)&&$this->position>=$this->counter){$this->counter=$this->position+1;}")?;
                    }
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
        self.emit(&[Semi])
    }
    // A terminal loop has separate first and subsequent suspension states.
    // Statements after yield run when the caller resumes the generator.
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
        if token(body, end + 1) != Lb {
            return Err(fail());
        }
        let close = map[end + 1];
        let header = &body[start + 2..end];
        let (init, cond, step) = if body[start].k == For {
            let mut parts = header.split(|t| t.k == Semi);
            let tuple = (
                parts.next().ok_or_else(fail)?,
                parts.next().ok_or_else(fail)?,
                parts.next().ok_or_else(fail)?,
            );
            if parts.next().is_some() {
                return Err(fail());
            }
            tuple
        } else {
            (&body[..0], header, &body[..0])
        };
        if cond.is_empty() {
            return Err(fail());
        }
        let mut pre = &body[..start];
        let loop_body = &body[end + 2..close];
        let (before, expr, incoming, after) = loop_yield(loop_body)?;

        let mut n = 0;
        let mut index = 0;
        self.state(n)?;
        if has_yield(pre) {
            let (prior, value, receive, remainder) = loop_yield(pre)?;
            self.straight_effects(prior)?;
            self.suspend(&mut n, value, &mut index)?;
            self.receive(receive)?;
            pre = remainder;
        }
        // Keep the original closed domain for unbounded bare-yield loops.
        if n == 0
            && incoming.is_empty()
            && after.is_empty()
            && !cond.iter().any(|t| matches!(t.k, Var(_)))
        {
            return Err(fail());
        }
        self.straight_effects(pre)?;
        self.expression(init)?;
        self.template(b"<?php ;}else{if($this->pc<0){return;}")?;
        self.receive(incoming)?;
        self.straight_effects(after)?;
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
                self.expression(step)?;
            }
            self.emit(&[Semi])?;
        }
        self.emit(&[Rb, If, Lp])?;
        self.expression(cond)?;
        self.emit(&[Rp, Lb])?;
        self.straight_effects(before)?;
        self.yield_value(expr, &mut index)?;
        self.template(b"<?php if($this->pc===")?;
        self.emit(&[Num(STATES[n])])?;
        self.template(b"<?php ){$this->pc=")?;
        self.emit(&[Num(STATES[n + 1])])?;
        self.template(b"<?php ;}else{$this->pc=")?;
        self.emit(&[Num(STATES[n + 2])])?;
        self.template(b"<?php ;}return;}$this->pc=-1;$this->position=null;$this->item=null;")?;
        self.loop_return(&body[close + 1..])?;
        self.emit(&[Rb, Rb])
    }
    fn loop_return(&mut self, tail: &[Token<'a>]) -> Result<()> {
        if tail.is_empty() {
            return Ok(());
        }
        if token(tail, 0) != Return
            || tail.last().is_none_or(|t| t.k != Semi)
            || tail[..tail.len() - 1].iter().any(|t| t.k == Semi)
        {
            return Err(fail());
        }
        if tail.len() > 2 {
            self.template(b"<?php $this->result=")?;
            self.expression(&tail[1..tail.len() - 1])?;
            self.emit(&[Semi])?;
        }
        Ok(())
    }
    fn receive(&mut self, receiver: &[Token<'a>]) -> Result<()> {
        match receiver {
            [] => Ok(()),
            [v] if matches!(v.k, Var(_)) => {
                self.expression(receiver)?;
                self.emit(&[Assign, Var(b"sent"), Semi])
            }
            [f] if matches!(f.k, Name(_)) => self.emit(&[f.k, Lp, Var(b"sent"), Rp, Semi]),
            _ => Err(fail()),
        }
    }
    // A by-value foreach owns a single snapshot. Keep the keys in iteration
    // order and fetch one value per resume. Never rerun the input expression.
    fn array_loop(&mut self, body: &[Token<'a>], start: usize) -> Result<()> {
        let map = pairs(body)?;
        if token(body, start + 1) != Lp || (start > 0 && token(body, start - 1) != Semi) {
            return Err(fail());
        }
        let end = map[start + 1];
        if token(body, end + 1) != Lb {
            return Err(fail());
        }
        let close = map[end + 1];
        let sep = (start + 2..end)
            .find(|&i| body[i].k == As)
            .ok_or_else(fail)?;
        let (key, value) = match &body[sep + 1..end] {
            [Token { k: Var(v), .. }] => (None, *v),
            [Token { k: Var(k), .. }, Token { k: Arrow, .. }, Token { k: Var(v), .. }]
                if k != v =>
            {
                (Some(*k), *v)
            }
            _ => return Err(fail()),
        };
        let (before, expr, incoming, after) = loop_yield(&body[end + 2..close])?;
        self.template(b"<?php if($this->pc<0){return;}if($this->pc===0){")?;
        self.expression(&body[..start])?;
        self.template(b"<?php $this->sequence=")?;
        self.expression(&body[start + 2..sep])?;
        self.template(b"<?php ;$this->keys=array_keys($this->sequence);$this->offset=0;}else{")?;
        self.receive(incoming)?;
        self.straight_effects(after)?;
        self.template(b"<?php }$keys=$this->keys;$i=$this->offset;if($i<count($keys)){$key=$keys[$i];$table=$this->sequence;$this->offset=$i+1;")?;
        if let Some(k) = key {
            self.emit(&[Var(b"this"), Member, Name(k), Assign, Var(b"key"), Semi])?;
        }
        self.emit(&[
            Var(b"this"),
            Member,
            Name(value),
            Assign,
            Var(b"table"),
            Ls,
            Var(b"key"),
            Rs,
            Semi,
        ])?;
        self.straight_effects(before)?;
        self.yield_value(expr, &mut 0)?;
        self.template(b"<?php if($i===0){$this->pc=1;}else{$this->pc=2;}return;}$this->sequence=null;$this->keys=null;$this->pc=-1;$this->item=null;$this->position=null;")?;
        self.loop_return(&body[close + 1..])?;
        self.emit(&[Rb, Rb])
    }
    // A non-suspending protected region uses the VM's native unwind rules.
    // A return writes the generator result before finally runs, and a
    // return or throw in finally can replace that pending completion.
    fn native_region(&mut self, body: &[Token<'a>], depth: usize) -> Result<()> {
        if depth > 8 {
            return Err(fail());
        }
        let map = pairs(body)?;
        let mut at = 0;
        while at < body.len() {
            if body[at].k == Try {
                let close = protected_end(body, &map, at)?;
                let protected = map[at + 1];
                self.emit(&[Try, Lb])?;
                self.native_region(&body[at + 2..protected], depth + 1)?;
                self.emit(&[Rb])?;
                at = protected + 1;
                while token(body, at) == Catch {
                    let header_end = map[at + 1];
                    let handler_end = map[header_end + 1];
                    self.emit(&[Catch, Lp])?;
                    let scratch = Var(b"__jahCaught");
                    let mut field = None;
                    for t in &body[at + 2..header_end] {
                        if let Var(name) = t.k {
                            if field.replace(name).is_some() {
                                return Err(fail());
                            }
                            self.emit(&[scratch])?;
                        } else {
                            add(&mut self.v, *t, MAX)?;
                        }
                    }
                    self.emit(&[Rp, Lb])?;
                    if let Some(name) = field {
                        self.emit(&[
                            Var(b"this"),
                            Member,
                            Name(name),
                            Assign,
                            scratch,
                            Semi,
                            Unset,
                            Lp,
                            scratch,
                            Rp,
                            Semi,
                        ])?;
                    }
                    self.native_region(&body[header_end + 2..handler_end], depth + 1)?;
                    self.emit(&[Rb])?;
                    at = handler_end + 1;
                }
                if token(body, at) == Finally {
                    self.emit(&[Finally, Lb])?;
                    self.native_region(&body[at + 2..close], depth + 1)?;
                    self.emit(&[Rb])?;
                }
                at = close + 1;
                continue;
            }
            let mut end = at;
            while end < body.len() && body[end].k != Semi {
                if matches!(body[end].k, Lp | Ls) {
                    end = map[end] + 1;
                } else {
                    end += 1;
                }
            }
            if end == body.len() {
                return Err(fail());
            }
            let expr = &body[at..end];
            if token(expr, 0) == Return {
                self.template(b"<?php $this->result=")?;
                if expr.len() == 1 {
                    self.emit(&[Null])?;
                } else {
                    self.expression(&expr[1..])?;
                }
                self.template(
                    b"<?php ;$this->pc=-1;$this->position=null;$this->item=null;return;",
                )?;
            } else {
                if expr
                    .iter()
                    .any(|t| matches!(t.k, Break | Continue | Catch | Finally | Unset))
                {
                    return Err(fail());
                }
                self.expression(expr)?;
                self.emit(&[Semi])?;
            }
            at = end + 1;
        }
        Ok(())
    }
    fn machine(
        &mut self,
        origin: usize,
        id: &'a [u8],
        params: &[Token<'a>],
        body: &[Token<'a>],
        contracts: bool,
        bridge: bool,
    ) -> Result<()> {
        // Keep the user-facing signature intact. The private state class is
        // constructed positionally and can use disjoint names for its fields.
        let reserved = [
            (b"item".as_slice(), b"__jahItem".as_slice()),
            (b"result", b"__jahResult"),
            (b"position", b"__jahPosition"),
            (b"counter", b"__jahCounter"),
            (b"pc", b"__jahPc"),
            (b"delegate", b"__jahDelegate"),
            (b"offset", b"__jahOffset"),
            (b"resumed", b"__jahResumed"),
            (b"sequence", b"__jahSequence"),
            (b"keys", b"__jahKeys"),
        ];
        let remap = |tokens: &[Token<'a>]| -> Result<Vec<Token<'a>>> {
            let mut out = Vec::new();
            for mut t in tokens.iter().copied() {
                if let Var(name) = t.k {
                    if let Some((_, alias)) = reserved.iter().find(|(key, _)| *key == name) {
                        t.k = Var(alias);
                    }
                }
                add(&mut out, t, MAX)?;
            }
            Ok(out)
        };
        let collision = params
            .iter()
            .chain(body)
            .any(|t| reserved.iter().any(|(key, _)| t.k == Var(key)));
        let mapped;
        let (params, body) = if collision {
            if params.iter().chain(body).any(|t| {
                reserved.iter().any(|(_, alias)| t.k == Var(alias))
                    || matches!(t.k, Function | Fn | Interpolated(..))
            }) {
                return Err(fail());
            }
            mapped = (remap(params)?, remap(body)?);
            (mapped.0.as_slice(), mapped.1.as_slice())
        } else {
            (params, body)
        };
        let mut straight = Vec::new();
        // With a sole default arm the selector is still evaluated once.
        let body = if token(body, 0) == Switch && token(body, 1) == Lp {
            let m = pairs(body)?;
            let end = m[1];
            if token(body, end + 1) != Lb
                || m[end + 1] + 1 != body.len()
                || token(body, end + 2) != Default
                || token(body, end + 3) != Colon
                || body.iter().any(|t| matches!(t.k, Case | Break | Continue))
            {
                return Err(fail());
            }
            extend(&mut straight, &body[2..end])?;
            add(
                &mut straight,
                Token {
                    k: Semi,
                    pos: body[0].pos,
                },
                MAX,
            )?;
            extend(&mut straight, &body[end + 4..body.len() - 1])?;
            &straight[..]
        } else {
            body
        };
        let transparent = transparent_finally(body, 0)?;
        let body = transparent.as_deref().unwrap_or(body);
        let protected = protected::suspended(body)?;
        let loop_start = body.iter().position(|t| t.k == Foreach);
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
        // Class metadata links a generator back to its original method by
        // the position of the class token. Its synthetic members use the
        // body position instead, isolated from attributes on that method.
        add(&mut self.v, Token { k: Class, pos: origin }, MAX)?;
        self.emit(&[Name(id)])?;
        if contracts {
            self.emit(&[Extends, Name(b"Generator")])?;
        }
        self.emit(&[Lb])?;
        self.template(b"<?php private $pc=0;private $counter=0;private $position;private $item;private $result;")?;
        let delegates = body
            .windows(2)
            .any(|w| word(w[0].k, b"yield") && word(w[1].k, b"from"));
        if delegates {
            self.template(b"<?php private $delegate;private $offset;private $resumed=false;")?;
        }
        if loop_start.is_some() {
            if delegates
                || fields.contains(&b"sequence".as_slice())
                || fields.contains(&b"keys".as_slice())
            {
                return Err(fail());
            }
            self.template(b"<?php private $sequence; private $keys; private $offset;")?;
        }
        if protected {
            if delegates
                || fields.contains(&b"__pending".as_slice())
                || fields.contains(&b"__injected".as_slice())
            {
                return Err(fail());
            }
            self.template(b"<?php private $__pending;private $__injected;")?;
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
        if protected {
            self.template(b"<?php public function throw(Throwable $exception){$this->prime();if($this->pc<0){throw $exception;}$this->__injected=$exception;$this->advance(null);return $this->item;}")?;
        } else {
            self.template(b"<?php public function throw(Throwable $exception){$this->prime();$this->pc=-2;$this->position=null;$this->item=null;throw $exception;}")?;
        }
        self.template(
            b"<?php
      private function prime(){if($this->pc===0){$this->advance(null);}}
      public function valid(){$this->prime();return $this->pc>0;}
      public function current(){$this->prime();return $this->item;}
      public function key(){$this->prime();return $this->position;}
      public function next(){$this->prime();$this->advance(null);}
      public function send($sent){$this->prime();$this->advance($sent);return $this->item;}
      public function getReturn(){$this->prime();if($this->pc!==-1){throw new Exception(\"Cannot get return value of a generator that hasn't returned\");}return $this->result;}
      ",
        )?;
        if bridge {
            // A boxed value distinguishes suspend(null) from a completed
            // next(). The program counter remains on the active delegate.
            self.template(
                b"<?php public function jahFiberNext($raised){
                $this->prime();return $this->advance(null,true,$raised);
            }private function advance($sent,$inFiber=false,$raised=null){",
            )?;
        } else {
            self.template(b"<?php private function advance($sent){")?;
        }
        if delegates {
            self.template(b"<?php if($this->pc>0){$this->resumed=true;}")?;
        }
        if protected {
            return self.protected_machine(body);
        }
        if let Some(start) = loop_start {
            return self.array_loop(body, start);
        }
        if body.iter().any(|t| matches!(t.k, For | While)) {
            return self.terminal_loop(body);
        }
        let mut n = 0;
        let mut index = 0;
        self.state(n)?;
        let mut start = 0;
        let mut nested = 0usize;
        let mut guard = None;
        let native = if body.iter().any(|t| matches!(t.k, Try | If)) {
            Some(pairs(body)?)
        } else {
            None
        };
        for (end, t) in body.iter().enumerate() {
            if end < start {
                continue;
            }
            // The guard is evaluated once on entry. Resume points inside
            // its block bypass it and share the ordinary delegation logic.
            if end == start && delegates && t.k == If && token(body, end + 1) == Lp {
                let map = native.as_deref().ok_or_else(fail)?;
                let open = map[end + 1] + 1;
                if guard.is_some() || token(body, open) != Lb {
                    return Err(fail());
                }
                let close = map[open];
                if body[open + 1..close]
                    .iter()
                    .any(|t| matches!(t.k, Return | Try | If | Lb | Rb))
                {
                    return Err(fail());
                }
                self.template(b"<?php if(!(")?;
                self.expression(&body[end + 2..open - 1])?;
                self.template(b"<?php )){$this->pc=")?;
                guard = Some((close, self.v.len()));
                self.emit(&[Num(b"0"), Semi, Rb, Rb])?;
                self.state(n)?;
                start = open + 1;
                continue;
            }
            if let Some((close, patch)) = guard {
                if end == close {
                    if end != start {
                        return Err(fail());
                    }
                    n += 1;
                    let point = Num(*STATES.get(n).ok_or_else(fail)?);
                    self.v[patch].k = point;
                    self.template(b"<?php $this->pc=")?;
                    self.emit(&[point, Semi, Rb])?;
                    self.state(n)?;
                    start = end + 1;
                    guard = None;
                    continue;
                }
            }
            if end == start && t.k == Try {
                let map = native.as_deref().ok_or_else(fail)?;
                let close = protected_end(body, map, end)?;
                self.emit(&[Try, Lb])?;
                self.native_region(&body[end..=close], 0)?;
                self.template(b"<?php }catch(Throwable $__jahFailure){$this->pc=-2;$this->result=null;$this->position=null;$this->item=null;throw $__jahFailure;}")?;
                start = close + 1;
                continue;
            }
            match t.k {
                Lb | Lp | Ls => nested += 1,
                Rb | Rp | Rs => nested = nested.checked_sub(1).ok_or_else(fail)?,
                _ => {}
            }
            if nested != 0 || t.k != Semi {
                continue;
            }
            let s = &body[start..end];
            start = end + 1;
            if s.is_empty() {
                continue;
            }
            self.pos = s[0].pos;
            if bridge
                && word(s[0].k, b"Fiber")
                && token(s, 1) == Scope
                && word(token(s, 2), b"suspend")
                && token(s, 3) == Lp
                && pairs(s)?[3] + 1 == s.len()
            {
                // Only standalone calls following a yield are admitted.
                if n == 0 || guard.is_some() {
                    return Err(fail());
                }
                self.template(b"<?php $pause=")?;
                if s.len() == 5 {
                    self.emit(&[Null])?;
                } else {
                    self.expression(&s[4..s.len() - 1])?;
                }
                self.template(b"<?php ;if(!$inFiber){$this->pc=-2;throw new ")?;
                self.emit(&[Name(b"\0FiberError")])?;
                self.template(b"<?php ('Cannot suspend outside of a fiber');}$this->pc=")?;
                n += 1;
                self.emit(&[
                    Num(*STATES.get(n).ok_or_else(fail)?),
                    Semi,
                    Return,
                    Ls,
                    Var(b"pause"),
                    Rs,
                    Semi,
                    Rb,
                ])?;
                self.state(n)?;
                self.template(b"<?php if($raised!==null){$this->pc=-2;throw $raised;}")?;
                continue;
            }
            // Keep a nested closure's formal parameters and locals in its own frame.
            // Only a plain, unbound closure with no lexical captures is admitted.
            if matches!(s[0].k, Var(_))
                && token(s, 1) == Assign
                && token(s, 2) == Function
                && token(s, 3) == Lp
                && !s
                    .iter()
                    .any(|t| matches!(t.k, Use | Var(b"this")) || word(t.k, b"yield"))
            {
                let m = pairs(s)?;
                let open = m[3] + 1;
                if token(s, open) != Lb || m[open] + 1 != s.len() {
                    return Err(fail());
                }
                self.expression(&s[..2])?;
                extend(&mut self.v, &s[2..])?;
                self.emit(&[Semi])?;
                continue;
            }
            if let Some(y) = (0..s.len()).find(|&i| yield_at(s, i)) {
                if word(token(s, y + 1), b"from") {
                    // A sole argument delegates before invoking the callee.
                    // Its value is the delegate's return value, not its last item.
                    let call = y == 2
                        && matches!(s[0].k, Name(_))
                        && s[1].k == Lp
                        && pairs(s)?[1] + 1 == s.len();
                    let target = &s[y + 2..s.len() - usize::from(call)];
                    // A suspended array element takes its value from send().
                    // Materialize that singleton in the current advance frame.
                    let mut sent_item = false;
                    if token(target, 0) == Ls
                        && word(token(target, 1), b"yield")
                        && pairs(target)?[0] + 1 == target.len()
                        && !target[2..target.len() - 1]
                            .iter()
                            .any(|t| matches!(t.k, Comma | Arrow))
                    {
                        self.suspend(&mut n, &target[2..target.len() - 1], &mut index)?;
                        sent_item = true;
                    }
                    if target.is_empty()
                        || y != 0
                            && !call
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
                    if sent_item {
                        self.emit(&[Ls, Var(b"sent"), Rs])?;
                    } else if token(target, 0) == New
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
                    if contracts {
                        self.template(b"<?php ;if($this->delegate instanceof IteratorAggregate){$this->delegate=$this->delegate->getIterator();}")?;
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
                                ")?;
                    if bridge {
                        self.template(b"<?php if($inFiber){$pause=$inner->jahFiberNext($raised);if($pause!==null){return $pause;}}else")?;
                    }
                    self.template(
                        b"<?php if($sent===null){$inner->next();}else{$inner->send($sent);}
                            }
                            if($inner->valid()){
                                $this->position=$inner->key();
                                $this->item=$inner->current();
                                $this->offset=1;
                                return;
                            }
                            $answer=$inner->getReturn();
                        }
                        $this->delegate=null;",
                    )?;
                    if call {
                        self.emit(&[s[0].k, Lp, Var(b"answer"), Rp, Semi])?;
                    } else if y == 2 {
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
                } else if matches!(s[y - 1].k, Lp | Comma | Colon)
                    && s.last().is_some_and(|t| t.k == Rp)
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
                                | Member
                                | New
                                | Assign
                        )
                    })
                {
                    // The final argument can itself have a value to yield. Save it
                    // now, and substitute the caller's send value on resumption.
                    let m = pairs(s)?;
                    let close = (0..y)
                        .rev()
                        .find(|&j| s[j].k == Lp && m[j] > y)
                        .map(|j| m[j])
                        .ok_or_else(fail)?;
                    if !s[close..].iter().all(|t| t.k == Rp) {
                        return Err(fail());
                    }
                    let binary = matches!(token(s, y + 1), Mul | Div | Mod | Dot | Pow);
                    let rest = if binary { y + 1 } else { close };
                    self.suspend(&mut n, &s[y + 1..rest], &mut index)?;
                    self.expression(&s[..y])?;
                    self.emit(&[Var(b"sent")])?;
                    self.expression(&s[rest..])?;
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
                self.effect(s)?;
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
// A finally body containing only no-op statements has no cleanup to
// resume or run on close. Preserve all source positions in the try body.
fn transparent_finally<'a>(body: &[Token<'a>], depth: usize) -> Result<Option<Vec<Token<'a>>>> {
    if depth > 8 {
        return Err(fail());
    }
    if !body.iter().any(|t| t.k == Try) {
        return Ok(None);
    }
    let map = pairs(body)?;
    let mut output = Vec::new();
    let mut anchor = 0;
    let mut at = 0;
    while at < body.len() {
        if body[at].k == Try && token(body, at + 1) == Lb {
            let end = map[at + 1];
            if token(body, end + 1) == Finally && token(body, end + 2) == Lb {
                let close = map[end + 2];
                if body[end + 3..close].iter().all(|t| t.k == Semi) {
                    extend(&mut output, &body[anchor..at])?;
                    let protected = &body[at + 2..end];
                    let nested = transparent_finally(protected, depth + 1)?;
                    extend(&mut output, nested.as_deref().unwrap_or(protected))?;
                    anchor = close + 1;
                    at = anchor;
                    continue;
                }
            }
        }
        at += 1;
    }
    if anchor == 0 {
        return Ok(None);
    }
    extend(&mut output, &body[anchor..])?;
    Ok(Some(output))
}
// The checked region remains entirely inside the active VM frame.
fn protected_end(body: &[Token<'_>], map: &[usize], start: usize) -> Result<usize> {
    if token(body, start + 1) != Lb {
        return Err(fail());
    }
    let protected = map[start + 1];
    let mut end = protected;
    while token(body, end + 1) == Catch {
        if token(body, end + 2) != Lp {
            return Err(fail());
        }
        let open = map[end + 2] + 1;
        if token(body, open) != Lb {
            return Err(fail());
        }
        end = map[open];
    }
    if token(body, end + 1) == Finally {
        if token(body, end + 2) != Lb {
            return Err(fail());
        }
        end = map[end + 2];
    }
    if end == protected {
        return Err(fail());
    }
    Ok(end)
}
// Locate a single yield statement in a linear block. A supported
// receiver either stores the sent value or calls a one-argument function.
type YieldParts<'slice, 'source> = (
    &'slice [Token<'source>],
    &'slice [Token<'source>],
    &'slice [Token<'source>],
    &'slice [Token<'source>],
);
fn loop_yield<'slice, 'source>(
    body: &'slice [Token<'source>],
) -> Result<YieldParts<'slice, 'source>> {
    let map = pairs(body)?;
    let mut start = 0;
    let mut i = 0;
    let mut found = None;
    while i < body.len() {
        if matches!(body[i].k, Lp | Ls | Lb) {
            i = map[i] + 1;
            continue;
        }
        if body[i].k == Semi {
            let statement = &body[start..i];
            if has_yield(statement) {
                if found.is_some() {
                    return Err(fail());
                }
                let mut left = start;
                let mut right = i;
                let mut receive = &statement[..0];
                if matches!(token(statement, 0), Var(_)) && token(statement, 1) == Assign {
                    receive = &statement[..1];
                    left += 2;
                } else if matches!(token(statement, 0), Name(_))
                    && token(statement, 1) == Lp
                    && map[start + 1] + 1 == i
                {
                    receive = &statement[..1];
                    left += 1;
                }
                while left < right && body[left].k == Lp && map[left] + 1 == right {
                    left += 1;
                    right -= 1;
                }
                let expr = &body[left..right];
                if !word(token(expr, 0), b"yield")
                    || word(token(expr, 1), b"from")
                    || expr[1..].iter().any(|t| word(t.k, b"yield"))
                {
                    return Err(fail());
                }
                found = Some((&body[..start], &expr[1..], receive, &body[i + 1..]));
            }
            start = i + 1;
        }
        i += 1;
    }
    if start != body.len() {
        return Err(fail());
    }
    found.ok_or_else(fail)
}
// In an arrow, the value sent to a bare yield (or the delegate return)
// becomes the generator return value. Leave any outer arrow in its own
// lexical frame and capture only the inner arrow's free variables.
fn arrow_generators<'a>(ts: Vec<Token<'a>>) -> Result<Vec<Token<'a>>> {
    if !ts.iter().any(|t| t.k == Fn) {
        return Ok(ts);
    }
    let map = pairs(&ts)?;
    let mut out = Code {
        v: Vec::new(),
        pos: 0,
    };
    let mut i = 0;
    while i < ts.len() {
        if ts[i].k != Fn
            || token(&ts, i + 1) != Lp
            || token(&ts, map[i + 1] + 1) != Arrow
            || !word(token(&ts, map[i + 1] + 2), b"yield")
        {
            add(&mut out.v, ts[i], MAX)?;
            i += 1;
            continue;
        }
        let right = map[i + 1];
        let mut end = right + 2;
        while end < ts.len() && !matches!(ts[end].k, Semi | Comma | Rp | Rs | Rb | Eof) {
            end = match ts[end].k {
                Lp | Ls | Lb => map[end] + 1,
                _ => end + 1,
            };
        }
        let mut captures = Vec::new();
        let mut parameters = Vec::new();
        for t in &ts[i + 2..right] {
            if let Var(name) = t.k {
                add(&mut parameters, name, 32)?;
            }
        }
        for t in &ts[right + 2..end] {
            match t.k {
                Var(n) if n != b"this" && !parameters.contains(&n) && !captures.contains(&n) => {
                    add(&mut captures, n, 32)?
                }
                Function | Fn | Assign | Update(_) | Inc | Dec => return Err(fail()),
                _ => {}
            }
        }
        out.pos = ts[i].pos;
        out.emit(&[Function])?;
        extend(&mut out.v, &ts[i + 1..=right])?;
        if !captures.is_empty() {
            out.emit(&[Use, Lp])?;
            for (j, n) in captures.into_iter().enumerate() {
                if j != 0 {
                    out.emit(&[Comma])?;
                }
                out.emit(&[Var(n)])?;
            }
            out.emit(&[Rp])?;
        }
        out.emit(&[Lb, Return])?;
        extend(&mut out.v, &ts[right + 2..end])?;
        out.emit(&[Semi, Rb])?;
        i = end;
    }
    Ok(out.v)
}
pub(in crate::compiler::link) fn lower<'a>(
    ts: Vec<Token<'a>>,
    types: &mut Vec<(&'a [u8], &'a [u8])>,
) -> Result<Vec<Token<'a>>> {
    if !has_yield(&ts) {
        return Ok(ts);
    }
    if ts
        .iter()
        .any(|t| t.k == Namespace || IDS.iter().any(|id| word(t.k, id)))
    {
        return Err(fail());
    }
    let bridge = ts
        .windows(2)
        .any(|w| w[0].k == Class && word(w[1].k, b"Fiber"))
        && ts
            .windows(3)
            .any(|w| word(w[0].k, b"Fiber") && w[1].k == Scope && word(w[2].k, b"suspend"));
    let contracts = ts
        .iter()
        .any(|t| t.k == Interface || word(t.k, b"IteratorAggregate"));
    let ts = arrow_generators(ts)?;
    let map = pairs(&ts)?;
    let mut out = Code {
        v: Vec::new(),
        pos: 0,
    };
    let mut machines = Code {
        v: Vec::new(),
        pos: 0,
    };
    if contracts {
        // Represent the builtin hierarchy in the normal class graph. Method
        // covariance and return values are checked by the regular compiler.
        machines.template(b"<?php interface Traversable {} interface Iterator extends Traversable {} interface IteratorAggregate extends Traversable { public function getIterator(); } abstract class Generator implements Iterator {}")?;
    }
    let mut i = 0;
    while i < ts.len() {
        let t = ts[i];
        out.pos = t.pos;
        if contracts
            && t.k == NamespaceSeparator
            && i > 0
            && matches!(ts[i - 1].k, Implements | Extends)
            && word(token(&ts, i + 1), b"IteratorAggregate")
        {
            i += 1;
            continue;
        }
        let by_ref = token(&ts, i + 1) == Amp;
        let head = i + 1 + usize::from(by_ref);
        let closure = token(&ts, head) == Lp;
        let left = head + usize::from(!closure);
        if t.k == Function
            && (closure || matches!(token(&ts, head), Name(_)))
            && token(&ts, left) == Lp
        {
            let right = map[left];
            let mut open = right + 1;
            let captures = if closure && token(&ts, open) == Use && token(&ts, open + 1) == Lp {
                let from = open + 2;
                open = map[open + 1] + 1;
                &ts[from..open - 1]
            } else {
                &ts[..0]
            };
            if token(&ts, open) == Semi {
                add(&mut out.v, t, MAX)?;
                i += 1;
                continue;
            }
            let mut signature_end = open;
            if token(&ts, open) == Colon {
                let limit = (open + 1..ts.len())
                    .find(|&j| matches!(ts[j].k, Lb | Semi))
                    .ok_or_else(fail)?;
                let contains_yield = ts[limit].k == Lb && has_yield(&ts[limit + 1..map[limit]]);
                // Leave unrelated typed declarations to the ordinary parser.
                if !contains_yield {
                    add(&mut out.v, t, MAX)?;
                    i += 1;
                    continue;
                }
                let mut accepts = false;
                for part in ts[open + 1..limit].split(|t| t.k == BitOr) {
                    let part = if token(part, 0) == NamespaceSeparator {
                        &part[1..]
                    } else {
                        part
                    };
                    if part.len() != 1
                        || !matches!(part[0].k, Name(_) | True | False | Null | Array)
                    {
                        return Err(fail());
                    }
                    accepts |= [
                        b"Iterator".as_slice(),
                        b"Generator",
                        b"Traversable",
                        b"iterable",
                        b"mixed",
                        b"object",
                    ]
                    .iter()
                    .any(|n| word(part[0].k, n));
                }
                if !accepts {
                    return Err(fail());
                }
                open = limit;
                if contracts {
                    signature_end = open;
                }
            }
            if token(&ts, open) != Lb {
                return Err(fail());
            }
            let close = map[open];
            let body = &ts[open + 1..close];
            if has_yield(body) {
                // Synthetic iterator methods have a different lexical and called
                // class. These calls require the original declaration frame.
                if body.windows(3).any(|call| {
                    call[1].k == Lp && call[2].k == Rp
                        && [b"get_class".as_slice(), b"get_called_class", b"get_parent_class"]
                            .iter().any(|name| word(call[0].k, name))
                }) {
                    return Err(fail());
                }
                // A method returning a generator closure is not itself a generator.
                let nested = body.iter().position(|t| t.k == Function);
                if let Some(j) = nested {
                    let fun = open + 1 + j;
                    if token(&ts, fun + 1) == Lp && !has_yield(&body[..j]) {
                        let mut b = map[fun + 1] + 1;
                        if token(&ts, b) == Use && token(&ts, b + 1) == Lp {
                            b = map[b + 1] + 1;
                        }
                        if token(&ts, b) == Lb
                            && map[b] < close
                            && !has_yield(&ts[map[b] + 1..close])
                        {
                            extend(&mut out.v, &ts[i..fun])?;
                            i = fun;
                            continue;
                        }
                    }
                }
                // On a generator the ampersand marks the yielded slot, never
                // the returned object. Only support value consumers and simple
                // variable yields here. iteration() rejects reference bindings.
                if by_ref
                    && body.iter().enumerate().any(|(j, t)| {
                        word(t.k, b"yield")
                            && !matches!(
                                (token(body, j + 1), token(body, j + 2)),
                                (Semi, _) | (Var(_), Semi)
                            )
                    })
                {
                    return Err(fail());
                }
                let mut args = Vec::new();
                if right > left + 1 {
                    for arg in ts[left + 1..right].split(|t| t.k == Comma) {
                        let arg = match arg {
                            [v, Token { k: Assign, .. }, Token {
                                k: Num(_) | Str(..) | True | False | Null,
                                ..
                            }] if matches!(v.k, Var(_)) => &arg[..1],
                            _ => arg,
                        };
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
                if !captures.is_empty() {
                    for group in captures.split(|t| t.k == Comma) {
                        let [v] = group else { return Err(fail()) };
                        if !matches!(v.k, Var(_)) {
                            return Err(fail());
                        }
                        if !args.is_empty() {
                            add(
                                &mut args,
                                Token {
                                    k: Comma,
                                    pos: v.pos,
                                },
                                64,
                            )?;
                        }
                        add(&mut args, *v, 64)?;
                    }
                }
                let receiver = body.iter().any(|t| t.k == Var(b"this"));
                if receiver
                    && args
                        .iter()
                        .chain(body)
                        .any(|t| t.k == Var(b"__jahGeneratorReceiver"))
                {
                    return Err(fail());
                }
                let mut bound = Vec::new();
                let body = if receiver {
                    // The generated state object has its own $this. Preserve the
                    // original sender separately for a method or bound closure.
                    if body.iter().any(|t| matches!(t.k, Function | Fn)) {
                        return Err(fail());
                    }
                    if !args.is_empty() {
                        add(
                            &mut args,
                            Token {
                                k: Comma,
                                pos: t.pos,
                            },
                            64,
                        )?;
                    }
                    add(
                        &mut args,
                        Token {
                            k: Var(b"__jahGeneratorReceiver"),
                            pos: t.pos,
                        },
                        64,
                    )?;
                    for mut item in body.iter().copied() {
                        if item.k == Var(b"this") {
                            item.k = Var(b"__jahGeneratorReceiver");
                        }
                        add(&mut bound, item, MAX)?;
                    }
                    &bound[..]
                } else {
                    body
                };
                let params = &args[..];
                let id = *IDS.get(types.len()).ok_or_else(fail)?;
                let label = if closure {
                    b"{closure}".as_slice()
                } else {
                    name(ts[head].k)?
                };
                add(types, (id, label), IDS.len())?;
                // Attributes use the original function token's position.
                // Anchor synthetic methods to the body so they cannot inherit
                // the wrapper's Override or Deprecated metadata.
                machines.pos = ts[open].pos;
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
                    machines.machine(t.pos, id, &[field], &adjusted, contracts, bridge)?;
                    add(&mut out.v, t, MAX)?;
                    extend(&mut out.v, &ts[head..right])?;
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
                    machines.machine(t.pos, id, params, body, contracts, bridge)?;
                    // As for ordinary functions, retain surplus positional
                    // arguments while forwarding only declared parameters.
                    let surplus = !closure
                        && right == left + 1
                        && ts
                            .windows(3)
                            .any(|w| word(w[0].k, label) && w[1].k == Lp && w[2].k != Rp)
                        && !ts
                            .windows(2)
                            .any(|w| matches!(w[0].k, Name(_)) && w[1].k == Colon);
                    if surplus {
                        add(&mut out.v, t, MAX)?;
                        extend(&mut out.v, &ts[head..right])?;
                        out.emit(&[Ellipsis, Var(b"\0extra")])?;
                        extend(&mut out.v, &ts[right..signature_end])?;
                    } else {
                        add(&mut out.v, t, MAX)?;
                        extend(&mut out.v, &ts[head..signature_end])?;
                    }
                    out.emit(&[Lb, Return, New, Name(id), Lp])?;
                    if receiver {
                        extend(&mut out.v, &params[..params.len() - 1])?;
                        out.emit(&[Var(b"this")])?;
                    } else {
                        extend(&mut out.v, params)?;
                    }
                }
                out.emit(&[Rp, Semi, Rb])?;
                i = close + 1;
                continue;
            }
        }
        if yield_at(&ts, i) {
            return Err(fail());
        }
        add(&mut out.v, t, MAX)?;
        i += 1;
    }
    if types.is_empty() {
        return Err(fail());
    }
    extend(&mut machines.v, &out.v)?;
    iteration(&machines.v, 0, contracts)
}
fn iteration<'a>(ts: &[Token<'a>], depth: usize, contracts: bool) -> Result<Vec<Token<'a>>> {
    let map = pairs(ts)?;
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
        if input.is_empty() || !matches!(input[0].k, Name(_) | Var(_) | New) {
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
        const ITERATORS: [&[u8]; 4] = [b"\0iterator", b"\0iter1", b"\0iter2", b"\0iter3"];
        let iter = Var(*ITERATORS.get(depth).ok_or_else(fail)?);
        o.pos = ts[i].pos;
        o.emit(&[For, Lp, iter, Assign])?;
        extend(&mut o.v, input)?;
        if contracts {
            o.emit(&[
                Comma,
                iter,
                Assign,
                iter,
                InstanceOf,
                Name(b"IteratorAggregate"),
                Question,
                iter,
                Member,
                Name(b"getIterator"),
                Lp,
                Rp,
                Colon,
                iter,
            ])?;
        }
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
        if block && ts[begin..stop].iter().any(|t| t.k == Foreach) {
            let inner = iteration(&ts[begin..stop], depth + 1, contracts)?;
            extend(&mut o.v, &inner)?;
            o.emit(&[Rb])?;
        } else {
            extend(&mut o.v, &ts[begin..=stop])?;
        }
        if !block {
            o.emit(&[Rb])?;
        }
        o.emit(&[Unset, Lp, iter, Rp, Semi])?;
        i = stop + 1
    }
    Ok(o.v)
}
