//! Request-local static storage. Root slots live in the oldest frame, so
//! references, suspended callers and collection use the usual heap protocols.
use super::*;
impl Parser<'_> {
    pub(in crate::compiler) fn plan_statics(&mut self) -> Result<()> {
        if !self
            .ts
            .windows(2)
            .any(|p| p[0].k == Static && matches!(p[1].k, Var(_)))
        {
            return Ok(());
        }
        let map = pairs(&self.ts)?;
        let mut scopes = Vec::new();
        let mut seen = Vec::new();
        for i in 0..self.ts.len() {
            while scopes.last().is_some_and(|&end| end <= i) {
                scopes.pop();
            }
            if self.ts[i].k == Lb {
                add(&mut scopes, map[i], 128)?
            }
            if self.ts[i].k == Function && token(&self.ts, i + 1) == Lp {
                let start = (i + 2..self.ts.len())
                    .find(|&j| self.ts[j].k == Lb)
                    .ok_or_else(fail)?;
                // A closure constructed repeatedly needs storage per object.
                if !scopes.is_empty()
                    && self.ts[start..map[start]]
                        .windows(2)
                        .any(|p| p[0].k == Static && matches!(p[1].k, Var(_)))
                {
                    return Err(fail());
                }
            }
            if self.ts[i].k != Static || !matches!(token(&self.ts, i + 1), Var(_)) {
                continue;
            }
            let mut j = i + 1;
            loop {
                let Var(n) = token(&self.ts, j) else {
                    return Err(fail());
                };
                let key = (scopes.last().copied(), n);
                if n == b"this" || seen.contains(&key) {
                    return Err(fail());
                }
                add(&mut seen, key, 128)?;
                let cell = self.slot()?;
                let flag = self.slot()?;
                add(&mut self.static_roots, (j, cell, flag), 128)?;
                j += 1;
                while j < self.ts.len() && !matches!(self.ts[j].k, Semi | Comma) {
                    if matches!(self.ts[j].k, Lb | Ls | Lp) {
                        j = map[j]
                    }
                    j += 1;
                }
                if token(&self.ts, j) != Comma {
                    break;
                }
                j += 1;
            }
        }
        Ok(())
    }
    pub(in crate::compiler) fn static_statement(&mut self, depth: usize) -> Result<bool> {
        if self.cur().k != Static || !matches!(token(&self.ts, self.at + 1), Var(_)) {
            return Ok(false);
        }
        self.take();
        loop {
            let &(_, root, initialized) = self
                .static_roots
                .iter()
                .find(|x| x.0 == self.at)
                .ok_or_else(fail)?;
            let local = self.named_slot()?;
            let flag = self.slot()?;
            self.emit(I::BindGlobal {
                dst: flag,
                root: initialized,
            })?;
            let begin = self.emit(I::JumpIfFalse {
                src: flag,
                target: 0,
            })?;
            let already = self.emit(I::Jump { target: 0 })?;
            self.patch(begin)?;
            let value = if self.eat(Assign) {
                self.expr(0, depth + 1)?
            } else {
                self.constant(crate::Value::Null)?
            };
            // A recursive initializer may have installed a value while evaluating
            // the expression. Only the first successful evaluation commits.
            let commit = self.emit(I::JumpIfFalse {
                src: flag,
                target: 0,
            })?;
            let nested = self.emit(I::Jump { target: 0 })?;
            self.patch(commit)?;
            let tmp = self.slot()?;
            self.emit(I::BindGlobal { dst: tmp, root })?;
            self.emit(I::Copy {
                dst: tmp,
                src: value,
            })?;
            let yes = self.constant(crate::Value::Bool(true))?;
            self.emit(I::Copy {
                dst: flag,
                src: yes,
            })?;
            self.patch(already)?;
            self.patch(nested)?;
            self.emit(I::BindGlobal { dst: local, root })?;
            if !self.eat(Comma) {
                break;
            }
        }
        self.expect(Semi)?;
        Ok(true)
    }
}

#[derive(Clone, Copy)]
struct Field<'a> {
    class: usize,
    name: &'a [u8],
    slot: &'static [u8],
    access: K<'a>,
    begin: usize,
    end: usize,
}
// Untyped static fields in closed modules. The declaring class owns the
// cell. Inheritance shares it unless the subclass declares another field.
pub(super) fn properties<'a>(ts: Vec<Token<'a>>) -> Result<Vec<Token<'a>>> {
    if !ts
        .windows(2)
        .any(|p| p[0].k == Scope && matches!(p[1].k, Var(_)))
        || !ts.iter().any(|t| t.k == Static)
    {
        return Ok(ts);
    }
    let map = pairs(&ts)?;
    let defs = declarations(&ts, &map)?;
    let mut fields: Vec<Field<'a>> = Vec::new();
    let mut out = Vec::new();
    let mut methods = Vec::new();
    for (class, d) in defs.iter().enumerate() {
        let mut i = d.open + 1;
        while i < d.end {
            let begin = i;
            while modifier(token(&ts, i)) {
                i += 1
            }
            let stop = (i..d.end)
                .find(|&j| matches!(ts[j].k, Lb | Semi))
                .ok_or_else(fail)?;
            if ts[stop].k == Lb {
                if ts[i].k == Function {
                    add(&mut methods, (stop, map[stop], class), CAP)?
                }
                i = map[stop] + 1;
                continue;
            }
            let mods = &ts[begin..i];
            if mods.iter().any(|t| t.k == Static) && ts[i].k != Function {
                let Var(key) = ts[i].k else {
                    return Err(fail());
                };
                if fields.len() >= 64
                    || fields.iter().any(|f| f.class == class && f.name == key)
                    || mods.iter().filter(|t| t.k == Static).count() != 1
                    || mods.iter().filter(|t| vis(t.k)).count() > 1
                    || mods.iter().any(|t| !vis(t.k) && t.k != Static)
                {
                    return Err(fail());
                }
                let access = mods.iter().find(|t| vis(t.k)).map_or(Public, |t| t.k);
                let slot = &[0xffu8; 65][..fields.len() + 1];
                add(
                    &mut fields,
                    Field {
                        class,
                        name: key,
                        access,
                        slot,
                        begin,
                        end: stop,
                    },
                    64,
                )?;
                let pos = ts[i].pos;
                for k in [Var(slot), Assign] {
                    add(&mut out, Token { k, pos }, MAX)?
                }
                if i + 1 == stop {
                    add(&mut out, Token { k: Null, pos }, MAX)?
                } else {
                    if token(&ts, i + 1) != Assign || i + 2 >= stop {
                        return Err(fail());
                    }
                    let mut depth = 0usize;
                    for t in &ts[i + 2..stop] {
                        match t.k {
                            Array | Num(_) | Str(..) | True | False | Null | Sub | Add | Arrow => {}
                            Ls | Lp => depth += 1,
                            Rs | Rp => depth = depth.checked_sub(1).ok_or_else(fail)?,
                            Comma if depth > 0 => {}
                            _ => return Err(fail()),
                        }
                    }
                    extend(&mut out, &ts[i + 2..stop])?;
                }
                add(&mut out, ts[stop], MAX)?;
            }
            i = stop + 1;
        }
    }
    if fields.is_empty() {
        return Ok(ts);
    }
    if ts.iter().any(|t| matches!(t.k, Namespace | Fn)) {
        return Err(fail());
    }
    let parent = |idx: usize| {
        let d = defs[idx];
        if token(&ts, d.start + 2) != Extends {
            return None;
        }
        defs[..idx]
            .iter()
            .position(|p| word(token(&ts, d.start + 3), p.id))
    };
    let mut refs = Vec::new();
    let mut bodies = Vec::new();
    for (j, t) in ts.iter().enumerate() {
        if t.k == Function && token(&ts, j + 1) != Lp {
            if let Some(open) = (j + 1..ts.len()).find(|&n| matches!(ts[n].k, Lb | Semi)) {
                if ts[open].k == Lb {
                    add(&mut bodies, (open, map[open]), CAP)?
                }
            }
        } else if t.k == Function {
            return Err(fail());
        }
        if t.k != Scope || j == 0 || token(&ts, j + 2) == Lp {
            continue;
        }
        let Var(key) = token(&ts, j + 1) else {
            continue;
        };
        let body = bodies
            .iter()
            .rev()
            .find(|&&(a, z)| a < j && j < z)
            .map(|p| p.0);
        let ctx = methods
            .iter()
            .find(|&&(a, z, _)| a < j && j < z)
            .map(|p| p.2);
        let owner = ts[j - 1].k;
        let mut idx = if word(owner, b"self") {
            ctx
        } else if word(owner, b"parent") {
            ctx.and_then(parent)
        } else {
            defs.iter().position(|d| word(owner, d.id))
        }
        .ok_or_else(fail)?;
        let field = loop {
            if let Some(f) = fields.iter().find(|f| f.class == idx && f.name == key) {
                break f;
            }
            idx = parent(idx).ok_or_else(fail)?;
        };
        if field.access == Private && ctx != Some(idx) {
            return Err(fail());
        }
        if field.access == Protected {
            let mut c = ctx.ok_or_else(fail)?;
            while c != idx {
                c = parent(c).ok_or_else(fail)?;
            }
        }
        if j >= 3 && matches!(ts[j - 2].k, New | Amp | NamespaceSeparator)
            || j >= 3 && ts[j - 3].k == Unset
        {
            return Err(fail());
        }
        add(&mut refs, (j - 1, body, field.slot), CAP)?;
    }
    if refs.is_empty() {
        return Err(fail());
    }
    let mut i = 0;
    while i < ts.len() {
        if let Some(f) = fields.iter().find(|f| f.begin == i) {
            i = f.end + 1;
            continue;
        }
        let pos = ts[i].pos;
        if let Some(&(_, _, v)) = refs.iter().find(|p| p.0 == i) {
            add(&mut out, Token { k: Var(v), pos }, MAX)?;
            i += 3;
            continue;
        }
        add(&mut out, ts[i], MAX)?;
        if ts[i].k == Lb {
            for f in &fields {
                if refs.iter().any(|p| p.1 == Some(i) && p.2 == f.slot) {
                    for k in [Name(b"global"), Var(f.slot), Semi] {
                        add(&mut out, Token { k, pos }, MAX)?
                    }
                }
            }
        }
        i += 1;
    }
    Ok(out)
}
