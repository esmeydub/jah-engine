//! Static composition for closed, unqualified modules. All generated tokens
//! pass through the regular class planner, expression parser and VM verifier.
use super::{err, CompileError, Parser, Token, I, K};
use K::*;
type Result<T> = std::result::Result<T, CompileError>;
const MAX: usize = 8192;
const CAP: usize = 256;
fn fail() -> CompileError {
    err(0, "unsupported module composition")
}
fn add<T>(v: &mut Vec<T>, x: T, limit: usize) -> Result<()> {
    crate::memory::reserve(v, 1, limit).map_err(|_| fail())?;
    v.push(x);
    Ok(())
}
fn extend<'a>(v: &mut Vec<Token<'a>>, ts: &[Token<'a>]) -> Result<()> {
    crate::memory::reserve(v, ts.len(), MAX).map_err(|_| fail())?;
    v.extend_from_slice(ts);
    Ok(())
}
fn token<'a>(t: &[Token<'a>], i: usize) -> K<'a> {
    t.get(i).map_or(Eof, |x| x.k)
}
fn word(k: K<'_>, s: &[u8]) -> bool {
    matches!(k,Name(n) if n.eq_ignore_ascii_case(s))
}
fn name(k: K<'_>) -> Result<&[u8]> {
    if let Name(n) = k {
        Ok(n)
    } else {
        Err(fail())
    }
}
fn vis(k: K<'_>) -> bool {
    matches!(k, Public | Private | Protected)
}
fn pairs(ts: &[Token<'_>]) -> Result<Vec<usize>> {
    if ts.len() > MAX {
        return Err(fail());
    }
    let mut stack = Vec::new();
    let mut map = Vec::new();
    map.try_reserve_exact(ts.len()).map_err(|_| fail())?;
    map.resize(ts.len(), 0);
    for (i, t) in ts.iter().enumerate() {
        match t.k {
            Lb | Lp | Ls => add(&mut stack, i, 128)?,
            Rb | Rp | Rs => {
                let a = stack.pop().ok_or_else(fail)?;
                if !matches!((ts[a].k, t.k), (Lb, Rb) | (Lp, Rp) | (Ls, Rs)) {
                    return Err(fail());
                }
                map[a] = i;
                map[i] = a;
            }
            _ => {}
        }
    }
    if stack.is_empty() {
        Ok(map)
    } else {
        Err(fail())
    }
}
fn modifier(k: K<'_>) -> bool {
    vis(k) || matches!(k, Final | Static | Abstract | Readonly)
}
fn first(t: &[Token<'_>], mut i: usize) -> usize {
    while i > 0 && modifier(t[i - 1].k) {
        i -= 1
    }
    i
}
#[derive(Clone, Copy)]
struct Decl<'a> {
    id: &'a [u8],
    start: usize,
    open: usize,
    end: usize,
    is_trait: bool,
}
fn declarations<'a>(ts: &[Token<'a>], map: &[usize]) -> Result<Vec<Decl<'a>>> {
    let mut defs: Vec<Decl<'a>> = Vec::new();
    let mut i = 0;
    while i < ts.len() {
        let k = ts[i].k;
        if k == Lb {
            i = map[i] + 1;
            continue;
        }
        let is_trait = word(k, b"trait");
        if (is_trait || matches!(k, Class | Interface)) && (i == 0 || ts[i - 1].k != Scope) {
            let id = name(token(ts, i + 1))?;
            if defs.iter().any(|d| d.id.eq_ignore_ascii_case(id)) {
                return Err(fail());
            }
            let open = (i + 2..ts.len())
                .find(|&j| matches!(ts[j].k, Lb | Semi))
                .ok_or_else(fail)?;
            if ts[open].k != Lb || is_trait && open != i + 2 {
                return Err(fail());
            }
            add(
                &mut defs,
                Decl {
                    id,
                    start: i,
                    open,
                    end: map[open],
                    is_trait,
                },
                64,
            )?;
            i = map[open] + 1;
        } else {
            i += 1
        }
    }
    Ok(defs)
}
fn compose<'a>(ts: &[Token<'a>]) -> Result<Vec<Token<'a>>> {
    let map = pairs(ts)?;
    let defs = declarations(ts, &map)?;
    let mut out = Vec::new();
    let mut cursor = 0;
    let mut used = 0u64;
    for d in &defs {
        extend(&mut out, &ts[cursor..d.start])?;
        cursor = d.end + 1;
        if d.is_trait {
            continue;
        }
        extend(&mut out, &ts[d.start..=d.open])?;
        let mut j = d.open + 1;
        let mut methods = Vec::new();
        while j < d.end {
            if ts[j].k == Function {
                add(&mut methods, name(token(ts, j + 1))?, 64)?
            }
            j = if ts[j].k == Lb { map[j] + 1 } else { j + 1 }
        }
        let mut imports = Vec::new();
        j = d.open + 1;
        while j < d.end {
            if ts[j].k != Use {
                let end = if ts[j].k == Lb { map[j] + 1 } else { j + 1 };
                extend(&mut out, &ts[j..end])?;
                j = end;
                continue;
            }
            let mut aliases = Vec::new();
            let mut excluded = Vec::new();
            let start = j + 1;
            let end = (start..d.end)
                .find(|&a| matches!(ts[a].k, Semi | Lb))
                .ok_or_else(fail)?;
            j = end + 1;
            if ts[end].k == Lb {
                while j < map[end] {
                    let owner = if token(ts, j + 1) == Scope {
                        let o = name(ts[j].k)?;
                        j += 2;
                        Some(o)
                    } else {
                        None
                    };
                    let m = name(ts[j].k)?;
                    if word(token(ts, j + 1), b"insteadof") {
                        let winner = owner.ok_or_else(fail)?;
                        let imported = |id: &[u8]| {
                            ts[start..end].iter().any(|t| word(t.k, id))
                                && defs.iter().any(|tr| {
                                    tr.is_trait
                                        && tr.id.eq_ignore_ascii_case(id)
                                        && ts[tr.open + 1..tr.end]
                                            .windows(2)
                                            .any(|pair| pair[0].k == Function && word(pair[1].k, m))
                                })
                        };
                        if !imported(winner) {
                            return Err(fail());
                        }
                        j += 2;
                        loop {
                            let loser = name(token(ts, j))?;
                            if loser.eq_ignore_ascii_case(winner) || !imported(loser) {
                                return Err(fail());
                            }
                            add(&mut excluded, (loser, m), 32)?;
                            j += 1;
                            if token(ts, j) == Semi {
                                j += 1;
                                break;
                            }
                            if token(ts, j) != Comma {
                                return Err(fail());
                            }
                            j += 1;
                        }
                        continue;
                    }
                    if token(ts, j + 1) != As {
                        return Err(fail());
                    }
                    j += 2;
                    let visibility = if vis(ts[j].k) {
                        j += 1;
                        Some(ts[j - 1])
                    } else {
                        None
                    };
                    let new = if ts[j].k == Semi {
                        None
                    } else {
                        j += 1;
                        Some(name(ts[j - 1].k)?)
                    };
                    if token(ts, j) != Semi {
                        return Err(fail());
                    }
                    j += 1;
                    add(&mut aliases, (owner, m, visibility, new, false), 32)?;
                }
                j += 1;
            }
            let mut a = start;
            while a < end {
                let id = name(ts[a].k)?;
                let (idx, tr) = defs
                    .iter()
                    .enumerate()
                    .find(|(_, x)| x.is_trait && x.id.eq_ignore_ascii_case(id))
                    .ok_or_else(fail)?;
                used |= 1 << idx;
                let mut x = tr.open + 1;
                while x < tr.end {
                    let from = x;
                    while modifier(ts[x].k) {
                        x += 1
                    }
                    if ts[x].k == Use {
                        return Err(fail());
                    }
                    if ts[x].k != Function {
                        let semi = (x..tr.end)
                            .find(|&v| matches!(ts[v].k, Semi | Lb))
                            .ok_or_else(fail)?;
                        if ts[semi].k != Semi {
                            return Err(fail());
                        }
                        extend(&mut imports, &ts[from..=semi])?;
                        x = semi + 1;
                        continue;
                    }
                    let m = name(ts[x + 1].k)?;
                    let open = (x + 2..tr.end)
                        .find(|&v| matches!(ts[v].k, Semi | Lb))
                        .ok_or_else(fail)?;
                    let stop = if ts[open].k == Lb {
                        map[open] + 1
                    } else {
                        open + 1
                    };
                    let mut emit = |new: &'a [u8], v: Option<Token<'a>>| -> Result<()> {
                        if let Some(tok) = v {
                            add(&mut imports, tok, MAX)?
                        }
                        for t in &ts[from..x] {
                            if v.is_none() || !vis(t.k) {
                                add(&mut imports, *t, MAX)?
                            }
                        }
                        add(&mut imports, ts[x], MAX)?;
                        add(
                            &mut imports,
                            Token {
                                k: Name(new),
                                pos: ts[x + 1].pos,
                            },
                            MAX,
                        )?;
                        for t in &ts[x + 2..stop] {
                            let mut t = *t;
                            if word(t.k, b"__TRAIT__") {
                                t.k = NameLiteral(tr.id)
                            } else if word(t.k, b"__METHOD__") {
                                return Err(fail());
                            }
                            add(&mut imports, t, MAX)?
                        }
                        Ok(())
                    };
                    let mut visibility = None;
                    for (owner, orig, v, new, seen) in &mut aliases {
                        if owner.is_some_and(|o| !o.eq_ignore_ascii_case(id))
                            || !orig.eq_ignore_ascii_case(m)
                        {
                            continue;
                        }
                        if *seen {
                            return Err(fail());
                        }
                        *seen = true;
                        if let Some(new) = new {
                            emit(new, *v)?
                        } else {
                            visibility = *v
                        }
                    }
                    if excluded
                        .iter()
                        .any(|(id2, n)| id2.eq_ignore_ascii_case(id) && n.eq_ignore_ascii_case(m))
                    {
                        x = stop;
                        continue;
                    }
                    if !methods.iter().any(|n| n.eq_ignore_ascii_case(m)) {
                        emit(m, visibility)?
                    } else if ts[open].k == Semi {
                        return Err(fail());
                    }
                    x = stop;
                }
                a += 1;
                if a < end {
                    if ts[a].k != Comma {
                        return Err(fail());
                    }
                    a += 1;
                }
            }
            if aliases.iter().any(|a| !a.4) {
                return Err(fail());
            }
        }
        extend(&mut out, &imports)?;
        add(&mut out, ts[d.end], MAX)?;
    }
    if defs
        .iter()
        .enumerate()
        .any(|(n, d)| d.is_trait && used & (1u64 << n) == 0)
    {
        return Err(fail());
    }
    extend(&mut out, &ts[cursor..])?;
    Ok(out)
}
fn promote<'a>(ts: &[Token<'a>]) -> Result<Vec<Token<'a>>> {
    let map = pairs(ts)?;
    let defs = declarations(ts, &map)?;
    let mut out = Vec::new();
    let mut cursor = 0;
    for d in defs {
        if ts[d.start].k != Class {
            continue;
        }
        let mut i = d.open + 1;
        while i < d.end {
            if ts[i].k == Lb {
                i = map[i] + 1;
                continue;
            }
            if ts[i].k != Function
                || !word(token(ts, i + 1), b"__construct")
                || token(ts, i + 2) != Lp
            {
                i += 1;
                continue;
            }
            let end = map[i + 2];
            if token(ts, end + 1) != Lb {
                break;
            }
            let mut props = Vec::new();
            let mut args = Vec::new();
            let mut init = Vec::new();
            let mut a = i + 3;
            while a < end {
                if vis(ts[a].k) {
                    let start = a;
                    a += 1;
                    if vis(ts[a].k) {
                        a += 1
                    }
                    if ts[a].k == Lp && word(token(ts, a + 1), b"set") && token(ts, a + 2) == Rp {
                        a += 3
                    }
                    let ty = a;
                    if ts[a].k == Question {
                        a += 1
                    }
                    if matches!(ts[a].k, Name(_) | Array) {
                        a += 1
                    }
                    let Var(n) = ts[a].k else { return Err(fail()) };
                    let pos = ts[a].pos;
                    extend(&mut props, &ts[start..=a])?;
                    add(&mut props, Token { k: Semi, pos }, MAX)?;
                    extend(&mut args, &ts[ty..a])?;
                    for k in [Var(b"this"), Member, Name(n), Assign, Var(n), Semi] {
                        add(&mut init, Token { k, pos }, MAX)?
                    }
                }
                while a < end {
                    if ts[a].k == Lb {
                        return Err(fail());
                    }
                    let b = if matches!(ts[a].k, Ls | Lp) {
                        map[a] + 1
                    } else {
                        a + 1
                    };
                    extend(&mut args, &ts[a..b])?;
                    a = b;
                    if ts[a - 1].k == Comma {
                        break;
                    }
                }
            }
            if !props.is_empty() {
                let m = first(ts, i);
                extend(&mut out, &ts[cursor..m])?;
                extend(&mut out, &props)?;
                extend(&mut out, &ts[m..i + 3])?;
                extend(&mut out, &args)?;
                extend(&mut out, &ts[end..=end + 1])?;
                extend(&mut out, &init)?;
                cursor = end + 2;
            }
            break;
        }
    }
    extend(&mut out, &ts[cursor..])?;
    Ok(out)
}

#[derive(Clone, Copy)]
struct Constant<'a> {
    owner: usize,
    key: &'a [u8],
    first: usize,
    last: usize,
    finalized: bool,
}
struct Constants<'t, 'a> {
    t: &'t [Token<'a>],
    defs: Vec<Decl<'a>>,
    values: Vec<Constant<'a>>,
    work: usize,
}
impl<'a> Constants<'_, 'a> {
    fn owner(&self, n: &[u8], ctx: Option<usize>) -> Option<usize> {
        if n.eq_ignore_ascii_case(b"self") {
            return ctx;
        }
        if n.eq_ignore_ascii_case(b"parent") {
            let d = self.defs[ctx?];
            if self.t[d.start + 2].k != Extends {
                return None;
            }
            return self
                .defs
                .iter()
                .position(|x| word(self.t[d.start + 3].k, x.id));
        }
        self.defs.iter().position(|x| x.id.eq_ignore_ascii_case(n))
    }
    fn lookup(&mut self, id: usize, key: &[u8], depth: usize) -> Result<Option<Constant<'a>>> {
        if depth >= 24 {
            return Err(fail());
        }
        self.work = self
            .work
            .checked_sub(self.values.len() + 1)
            .ok_or_else(fail)?;
        if let Some(c) = self.values.iter().find(|c| c.owner == id && c.key == key) {
            return Ok(Some(*c));
        }
        let d = self.defs[id];
        let mut found = None;
        for j in d.start + 2..d.open {
            if let Name(n) = self.t[j].k {
                if let Some(base) = self.owner(n, None) {
                    if let Some(c) = self.lookup(base, key, depth + 1)? {
                        if found.is_some_and(|old: Constant<'_>| old.owner != c.owner) {
                            return Err(fail());
                        }
                        found = Some(c)
                    }
                }
            }
        }
        Ok(found)
    }
    fn expand(
        &mut self,
        out: &mut Vec<Token<'a>>,
        start: usize,
        end: usize,
        ctx: Option<usize>,
        depth: usize,
    ) -> Result<()> {
        if depth > 24 {
            return Err(fail());
        }
        let mut i = start;
        while i < end {
            let t = self.t[i];
            let k = t.k;
            if let Name(n) = k {
                if i + 3 < end
                    && matches!(self.t[i + 1].k, Lp)
                    && self.t[i + 3].k == Rp
                    && (word(k, b"defined") || word(k, b"constant"))
                {
                    if let Str(s, _) = self.t[i + 2].k {
                        if let Some(p) = s.windows(2).position(|w| w == b"::") {
                            if let Some(id) = self.owner(&s[..p], ctx) {
                                if let Some(c) = self.lookup(id, &s[p + 2..], 0)? {
                                    if word(k, b"defined") {
                                        add(
                                            out,
                                            Token {
                                                k: True,
                                                pos: t.pos,
                                            },
                                            MAX,
                                        )?
                                    } else {
                                        self.value(out, c, depth)?
                                    }
                                    i += 4;
                                    continue;
                                }
                            }
                        }
                    }
                }
                if i + 2 < end && self.t[i + 1].k == Scope && token(self.t, i + 3) != Lp {
                    if let Name(member) = self.t[i + 2].k {
                        if let Some(id) = self.owner(n, ctx) {
                            let c = self.lookup(id, member, 0)?.ok_or_else(fail)?;
                            self.value(out, c, depth)?;
                            i += 3;
                            continue;
                        }
                    }
                }
            }
            add(out, t, MAX)?;
            i += 1
        }
        Ok(())
    }
    fn value(&mut self, out: &mut Vec<Token<'a>>, c: Constant<'a>, depth: usize) -> Result<()> {
        let group = c.last > c.first + 1;
        let pos = self.t[c.first].pos;
        if group {
            add(out, Token { k: Lp, pos }, MAX)?
        }
        self.expand(out, c.first, c.last, Some(c.owner), depth + 1)?;
        if group {
            add(out, Token { k: Rp, pos }, MAX)?
        }
        Ok(())
    }
}
fn constants<'a>(ts: &[Token<'a>]) -> Result<Vec<Token<'a>>> {
    let map = pairs(ts)?;
    let mut pool = Constants {
        t: ts,
        defs: declarations(ts, &map)?,
        values: Vec::new(),
        work: 1_000_000,
    };
    let mut omissions = Vec::new();
    for (owner, d) in pool.defs.iter().enumerate() {
        let mut i = d.open + 1;
        while i < d.end {
            if ts[i].k == Lb {
                i = map[i] + 1;
                continue;
            }
            if ts[i].k != ConstKeyword {
                i += 1;
                continue;
            }
            let begin = first(ts, i);
            let modifiers = &ts[begin..i];
            if modifiers.iter().any(|t| !matches!(t.k, Final | Public)) {
                return Err(fail());
            }
            let finalized = modifiers.iter().any(|t| t.k == Final);
            i += 1;
            loop {
                let key = name(ts[i].k)?;
                if token(ts, i + 1) != Assign
                    || pool.values.iter().any(|c| c.owner == owner && c.key == key)
                {
                    return Err(fail());
                }
                let start = i + 2;
                i = start;
                while i < d.end && !matches!(ts[i].k, Comma | Semi) {
                    match ts[i].k {
                        Lp | Ls => i = map[i] + 1,
                        Var(_) | New | Function | Lb | Member | NullsafeMember
                        | Interpolated(..) => return Err(fail()),
                        _ => i += 1,
                    }
                }
                if i >= d.end || start == i {
                    return Err(fail());
                }
                // The existing constant-expression grammar excludes runtime calls, writes and references.
                if start + 3 != i || ts[start + 1].k != Scope {
                    if ts[start..i].iter().any(|t| t.k == Scope) {
                        return Err(fail());
                    }
                    if super::global_constants::scan(ts, start, &mut pool.work)? != i {
                        return Err(fail());
                    }
                }
                add(
                    &mut pool.values,
                    Constant {
                        owner,
                        key,
                        first: start,
                        last: i,
                        finalized,
                    },
                    CAP,
                )?;
                i += 1;
                if ts[i - 1].k == Semi {
                    break;
                }
            }
            add(&mut omissions, (begin, i), CAP)?;
        }
    }
    for idx in 0..pool.values.len() {
        let c = pool.values[idx];
        let d = pool.defs[c.owner];
        for a in d.start + 2..d.open {
            if let Name(n) = ts[a].k {
                if let Some(base) = pool.owner(n, None) {
                    if pool.lookup(base, c.key, 0)?.is_some_and(|p| p.finalized) {
                        return Err(fail());
                    }
                }
            }
        }
    }
    for owner in 0..pool.defs.len() {
        for idx in 0..pool.values.len() {
            pool.lookup(owner, pool.values[idx].key, 0)?;
        }
    }
    let mut out = Vec::new();
    let mut cursor = 0;
    for idx in 0..pool.defs.len() {
        let d = pool.defs[idx];
        pool.expand(&mut out, cursor, d.open + 1, None, 0)?;
        cursor = d.open + 1;
        for &(start, end) in &omissions {
            if start > d.open && start < d.end {
                pool.expand(&mut out, cursor, start, Some(idx), 0)?;
                cursor = end
            }
        }
        pool.expand(&mut out, cursor, d.end + 1, Some(idx), 0)?;
        cursor = d.end + 1
    }
    pool.expand(&mut out, cursor, ts.len(), None, 0)?;
    Ok(out)
}
pub(super) fn prepare<'a>(mut ts: Vec<Token<'a>>) -> Result<Vec<Token<'a>>> {
    let traits = ts.iter().any(|t| word(t.k, b"trait"));
    let promoted = ts
        .windows(2)
        .any(|p| matches!(p[0].k, Lp | Comma) && vis(p[1].k));
    let constants_present = ts.iter().any(|t| t.k == ConstKeyword)
        && ts.iter().any(|t| matches!(t.k, Class | Interface));
    if !traits && !promoted && !constants_present {
        return Ok(ts);
    }
    if ts.iter().any(|t| t.k == Namespace) {
        if traits {
            return Err(fail());
        }
        return Ok(ts);
    }
    if traits {
        ts = compose(&ts)?
    }
    if promoted {
        ts = promote(&ts)?
    }
    if constants_present {
        ts = constants(&ts)?
    }
    Ok(ts)
}

#[derive(Default)]
pub(super) struct Labels<'a> {
    defs: Vec<(&'a [u8], usize, Option<usize>)>,
    jumps: Vec<(&'a [u8], usize, Option<usize>)>,
}
impl<'a> Parser<'a> {
    pub(super) fn branch(&mut self) -> Result<bool> {
        let Name(n) = self.cur().k else {
            return Ok(false);
        };
        let jump = n.eq_ignore_ascii_case(b"goto");
        if !jump && token(&self.ts, self.at + 1) != Colon {
            return Ok(false);
        }
        // Only enclosing regions matter. A completed try/catch may lie
        // between an ordinary jump and its target without owning either.
        let mut level = 0usize;
        for i in (1..self.at).rev() {
            match self.ts[i].k {
                Rb => level += 1,
                Lb if level > 0 => level -= 1,
                Lb if matches!(self.ts[i - 1].k, Try | Finally) => {
                    return Err(self.error("goto in protected region"));
                }
                Lb if self.ts[i - 1].k == Rp => {
                    let map = pairs(&self.ts)?;
                    let open = map[i - 1];
                    if open > 0 && self.ts[open - 1].k == Catch {
                        return Err(self.error("goto in catch"));
                    }
                }
                _ => {}
            }
        }
        if self.protected_depth != 0 || self.finally_depth != 0 {
            return Err(self.error("goto in protected region"));
        }
        let scope = self.loops.last().map(|l| l.head);
        self.take();
        if jump {
            let target = name(self.take().k)?;
            self.expect(Semi)?;
            let pc = self.emit(I::Jump { target: 0 })?;
            add(&mut self.labels.jumps, (target, pc, scope), CAP)?;
        } else {
            self.expect(Colon)?;
            if self.labels.defs.iter().any(|d| d.0 == n) {
                return Err(self.error("duplicate label"));
            }
            add(&mut self.labels.defs, (n, self.code.len(), scope), CAP)?;
        }
        Ok(true)
    }
    pub(super) fn resolve_labels(&mut self) -> Result<()> {
        let labels = std::mem::take(&mut self.labels);
        for (n, pc, scope) in labels.jumps {
            let &(_, target, dest) = labels.defs.iter().find(|x| x.0 == n).ok_or_else(fail)?;
            if dest != scope {
                return Err(self.error("goto crosses loop boundary"));
            }
            let I::Jump { target: slot } = self.code.get_mut(pc).ok_or_else(fail)? else {
                return Err(fail());
            };
            *slot = target;
        }
        Ok(())
    }
}

// Closed main-frame enums. One reserved CV per case keeps the singleton alive
// across branches and loops. Names with a NUL cannot occur in PHP identifiers.
#[derive(Clone, Copy)]
struct Variant<'a> {
    owner: &'a [u8],
    name: &'a [u8],
    value: Option<K<'a>>,
    slot: K<'a>,
}
pub(super) fn enums<'a>(ts: Vec<Token<'a>>, types: &mut Vec<&'a [u8]>) -> Result<Vec<Token<'a>>> {
    if !ts.iter().any(|t| word(t.k, b"enum")) {
        return Ok(ts);
    }
    let map = pairs(&ts)?;
    let mut out = Vec::new();
    let mut cases: Vec<Variant<'a>> = Vec::new();
    let mut body = Vec::new();
    let mut i = 0;
    while i < ts.len() {
        let t = ts[i];
        if !word(t.k, b"enum") {
            if matches!(
                t.k,
                Function
                    | Fn
                    | Namespace
                    | New
                    | Amp
                    | Unset
                    | Class
                    | Interface
                    | Extends
                    | Inc
                    | Dec
                    | Update(_)
                    | CoalesceAssign
            ) || word(t.k, b"trait")
            {
                return Err(fail());
            }
            if t.k == Assign && i >= 2 && matches!(ts[i - 2].k, Scope | Member | NullsafeMember) {
                return Err(fail());
            }
            if matches!(t.k, Member | NullsafeMember)
                && !word(token(&ts, i + 1), b"name")
                && !word(token(&ts, i + 1), b"value")
            {
                return Err(fail());
            }
            add(&mut body, t, MAX)?;
            i += 1;
            continue;
        }
        if i > 0 && !matches!(ts[i - 1].k, Semi | Rb) {
            return Err(fail());
        }
        let id = name(token(&ts, i + 1))?;
        let pos = t.pos;
        add(types, id, 64)?;
        i += 2;
        let backed = if token(&ts, i) == Colon {
            let kind = token(&ts, i + 1);
            if !word(kind, b"int") && !word(kind, b"string") {
                return Err(fail());
            }
            i += 2;
            Some(kind)
        } else {
            None
        };
        if token(&ts, i) != Lb {
            return Err(fail());
        }
        let end = map[i];
        i += 1;
        for k in [Final, Class, Name(id), Lb, Public, Var(b"name"), Semi] {
            add(&mut out, Token { k, pos }, MAX)?
        }
        if backed.is_some() {
            for k in [Public, Var(b"value"), Semi] {
                add(&mut out, Token { k, pos }, MAX)?
            }
        }
        add(&mut out, Token { k: Rb, pos }, MAX)?;
        while i < end {
            let pos = ts[i].pos;
            if ts[i].k != Case {
                return Err(fail());
            }
            let key = name(token(&ts, i + 1))?;
            i += 2;
            let value = if let Some(kind) = backed {
                if token(&ts, i) != Assign {
                    return Err(fail());
                }
                let v = token(&ts, i + 1);
                i += 2;
                match v {
                    Num(n)
                        if word(kind, b"int")
                            && n.iter().all(u8::is_ascii_digit)
                            && (n.len() == 1 || n[0] != b'0')
                            && std::str::from_utf8(n)
                                .ok()
                                .and_then(|s| s.parse::<i64>().ok())
                                .is_some() => {}
                    Str(n, _) if word(kind, b"string") && !n.contains(&b'\\') => {}
                    _ => return Err(fail()),
                }
                Some(v)
            } else {
                None
            };
            if token(&ts, i) != Semi
                || cases.iter().any(|c| {
                    c.owner == id
                        && (c.name == key || value.is_some() && same_literal(c.value, value))
                })
            {
                return Err(fail());
            }
            i += 1;
            if cases.len() >= 128 {
                return Err(fail());
            }
            let slot = Var(&[0u8; 128][..=cases.len()]);
            add(
                &mut cases,
                Variant {
                    owner: id,
                    name: key,
                    value,
                    slot,
                },
                128,
            )?;
            for k in [
                slot,
                Assign,
                New,
                Name(id),
                Semi,
                slot,
                Member,
                Name(b"name"),
                Assign,
                NameLiteral(key),
                Semi,
            ] {
                add(&mut out, Token { k, pos }, MAX)?
            }
            if let Some(v) = value {
                for k in [slot, Member, Name(b"value"), Assign, v, Semi] {
                    add(&mut out, Token { k, pos }, MAX)?
                }
            }
        }
        i += 1;
    }
    if cases.is_empty() {
        return Err(fail());
    }
    let mut i = 0;
    while i < body.len() {
        let t = body[i];
        let pos = t.pos;
        if let Some(id) = types.iter().find(|n| word(t.k, n)) {
            if token(&body, i + 1) == Scope {
                let method = token(&body, i + 2);
                let of_type = cases.iter().filter(|c| c.owner == *id);
                if word(method, b"cases") && token(&body, i + 3) == Lp && token(&body, i + 4) == Rp
                {
                    add(&mut out, Token { k: Ls, pos }, MAX)?;
                    for c in of_type {
                        add(&mut out, Token { k: c.slot, pos }, MAX)?;
                        add(&mut out, Token { k: Comma, pos }, MAX)?
                    }
                    add(&mut out, Token { k: Rs, pos }, MAX)?;
                    i += 5;
                    continue;
                }
                if (word(method, b"from") || word(method, b"tryFrom"))
                    && token(&body, i + 3) == Lp
                    && token(&body, i + 5) == Rp
                {
                    let arg = token(&body, i + 4);
                    let mut values = of_type.peekable();
                    let ty = values.peek().and_then(|c| c.value).ok_or_else(fail)?;
                    if !matches!((arg, ty), (Num(_), Num(_)) | (Str(..), Str(..))) {
                        return Err(fail());
                    }
                    let k = if let Some(c) = values.find(|c| same_literal(c.value, Some(arg))) {
                        c.slot
                    } else if word(method, b"tryFrom") {
                        Null
                    } else {
                        return Err(fail());
                    };
                    add(&mut out, Token { k, pos }, MAX)?;
                    i += 6;
                    continue;
                }
                let key = name(method)?;
                let c = of_type
                    .into_iter()
                    .find(|c| c.name == key)
                    .ok_or_else(fail)?;
                add(&mut out, Token { k: c.slot, pos }, MAX)?;
                i += 3;
                continue;
            }
        }
        add(&mut out, t, MAX)?;
        i += 1;
    }
    Ok(out)
}
fn same_literal(a: Option<K<'_>>, b: Option<K<'_>>) -> bool {
    match (a, b) {
        (Some(Str(a, _)), Some(Str(b, _))) => a == b,
        _ => a == b,
    }
}

impl Parser<'_> {
    // Literal formats are split once. Bind every value before formatting, even
    // unused extras, so argument side effects cannot change earlier snapshots.
    pub(super) fn formatted(&mut self, print: bool, d: usize) -> Result<usize> {
        let format = self.take();
        let Str(raw, style) = format.k else {
            return Err(fail());
        };
        let fmt = super::string_literal::decode(raw, style, self.limits.string_bytes, format.pos)?;
        let args = if self.eat(Comma) {
            self.bind_arguments(&[None; super::MAX_ARGS], 0, None, d)?
        } else {
            self.expect(Rp)?;
            [None; super::MAX_ARGS]
        };
        let bytes = fmt.as_bytes();
        let mut i = 0;
        let mut index = 0;
        let mut result = self.constant(super::Value::Bytes(
            super::ByteString::from_bytes(b"", self.limits.string_bytes).map_err(|_| fail())?,
        ))?;
        while i < bytes.len() {
            let part = if bytes[i] != b'%' || bytes.get(i + 1) == Some(&b'%') {
                let a = i;
                if bytes[i] == b'%' {
                    i += 2
                } else {
                    while i < bytes.len() && bytes[i] != b'%' {
                        i += 1
                    }
                }
                let s = if bytes[a] == b'%' {
                    b"%".as_slice()
                } else {
                    &bytes[a..i]
                };
                self.constant(super::Value::Bytes(
                    super::ByteString::from_bytes(s, self.limits.string_bytes)
                        .map_err(|_| fail())?,
                ))?
            } else {
                let kind = match bytes.get(i + 1) {
                    Some(b's') => super::CastKind::String,
                    Some(b'd') => super::CastKind::Int,
                    _ => return Err(fail()),
                };
                let src = args.get(index).copied().flatten().ok_or_else(fail)?;
                i += 2;
                index += 1;
                let dst = self.slot()?;
                self.emit(I::Cast { dst, src, kind })?;
                dst
            };
            let dst = self.slot()?;
            self.emit(I::Binary {
                dst,
                op: super::Op::Concat,
                left: result,
                right: part,
            })?;
            result = dst;
        }
        for slot in args.into_iter().flatten() {
            self.emit(I::Clear { slot })?;
        }
        if print {
            let dst = self.slot()?;
            self.emit(I::StringLength { dst, src: result })?;
            self.emit(I::Emit { src: result })?;
            Ok(dst)
        } else {
            Ok(result)
        }
    }
}

pub(super) enum Collect {
    Merge,
    Keys,
    Values,
    Map(usize),
}
impl Parser<'_> {
    pub(super) fn collect_array(
        &mut self,
        dst: usize,
        src: usize,
        mode: Collect,
        site: usize,
    ) -> Result<()> {
        if self.closed_foreach {
            return Err(fail());
        }
        let snapshot = self.slot()?;
        self.emit_at(I::Copy { dst: snapshot, src }, site, 0)?;
        let check = self.slot()?;
        self.emit(I::ArrayCount {
            dst: check,
            array: snapshot,
        })?;
        let cursor = self.constant(super::Value::Int(0))?;
        let key = self.slot()?;
        let value = self.slot()?;
        let head = self.code.len();
        let next = self.emit_at(
            I::ForeachNext {
                snapshot,
                cursor,
                key: Some(key),
                value,
                end: 0,
            },
            site,
            0,
        )?;
        match mode {
            Collect::Merge => {
                let test = self.slot()?;
                self.emit(I::TypeInspect {
                    op: super::execution::TypeOperation::IsString,
                    dst: test,
                    src: key,
                })?;
                let numeric = self.emit(I::JumpIfFalse {
                    src: test,
                    target: 0,
                })?;
                self.emit(I::ArraySet {
                    array: dst,
                    key: Some(key),
                    src: value,
                })?;
                let end = self.emit(I::Jump { target: 0 })?;
                self.patch(numeric)?;
                self.emit(I::ArraySet {
                    array: dst,
                    key: None,
                    src: value,
                })?;
                self.patch(end)?;
            }
            Collect::Keys | Collect::Values => {
                let src = if matches!(mode, Collect::Keys) {
                    key
                } else {
                    value
                };
                self.emit(I::ArraySet {
                    array: dst,
                    key: None,
                    src,
                })?;
            }
            Collect::Map(callable) => {
                let result = self.slot()?;
                let mut args = Vec::new();
                add(&mut args, value, super::MAX_ARGS)?;
                self.emit_at(
                    I::DynamicCall {
                        dst: result,
                        callable,
                        args,
                    },
                    site,
                    1,
                )?;
                self.emit(I::ArraySet {
                    array: dst,
                    key: Some(key),
                    src: result,
                })?;
                self.emit(I::Clear { slot: result })?;
            }
        }
        self.emit(I::Jump { target: head })?;
        self.patch(next)?;
        for slot in [snapshot, cursor, key, value, check] {
            self.emit(I::Clear { slot })?;
        }
        Ok(())
    }
    pub(super) fn array_builtin(
        &mut self,
        name: &[u8],
        depth: usize,
        site: usize,
    ) -> Result<usize> {
        let dst = self.slot()?;
        self.emit(I::ArrayNew { dst })?;
        if name.eq_ignore_ascii_case(b"array_merge") {
            let inputs = self.bind_arguments(&[None; super::MAX_ARGS], 0, None, depth)?;
            for src in inputs.into_iter().flatten() {
                self.collect_array(dst, src, Collect::Merge, site)?;
                self.emit(I::Clear { slot: src })?;
            }
        } else if name.eq_ignore_ascii_case(b"array_map") {
            let [Some(callback), Some(input), ..] = self.bind_arguments(
                &[Some(b"callback".as_slice()), Some(b"array")],
                0,
                None,
                depth,
            )?
            else {
                return Err(fail());
            };
            self.collect_array(dst, input, Collect::Map(callback), site)?;
            self.emit(I::Clear { slot: callback })?;
            self.emit(I::Clear { slot: input })?;
        } else {
            let input = self.bind_arguments(&[Some(b"array".as_slice())], 0, None, depth)?[0]
                .ok_or_else(fail)?;
            self.collect_array(
                dst,
                input,
                if name.eq_ignore_ascii_case(b"array_keys") {
                    Collect::Keys
                } else {
                    Collect::Values
                },
                site,
            )?;
            self.emit(I::Clear { slot: input })?;
        }
        Ok(dst)
    }
}
