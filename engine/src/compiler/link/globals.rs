//! Closed reference-return plans. The value path is an ordinary call. At
//! reference sites only, reattach the proven root after the call succeeds.
use super::*;

#[derive(Clone, Copy)]
pub(in crate::compiler) enum Root<'a> {
    Global(&'a [u8]),
    // A local with no other aliases can be moved to a fresh caller cell.
    Local,
}
pub(in crate::compiler) type Plans<'a> = Vec<(&'a [u8], Root<'a>)>;

// An arrow with no lexical captures and a literal global lookup must read
// the global at invocation time, exactly like an explicit plain closure.
pub(in crate::compiler) fn arrows<'a>(ts: Vec<Token<'a>>) -> Result<Vec<Token<'a>>> {
    if !ts.iter().any(|t| t.k == Fn) || !ts.iter().any(|t| t.k == Var(b"GLOBALS")) {
        return Ok(ts);
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < ts.len() {
        let t = ts[i];
        if t.k != Fn {
            add(&mut out, t, MAX)?;
            i += 1;
            continue;
        }
        if !matches!(
            ts.get(i + 1..i + 8),
            Some([
                Token { k: Lp, .. },
                Token { k: Rp, .. },
                Token { k: Arrow, .. },
                Token {
                    k: Var(b"GLOBALS"),
                    ..
                },
                Token { k: Ls, .. },
                Token { k: Str(..), .. },
                Token { k: Rs, .. }
            ])
        ) || !matches!(token(&ts, i + 8), Semi | Rp | Comma | Rs)
        {
            return Err(fail());
        }
        variants::emit(&mut out, t.pos, &[Function, Lp, Rp, Lb, Return])?;
        extend(&mut out, &ts[i + 4..i + 8])?;
        variants::emit(&mut out, ts[i + 7].pos, &[Semi, Rb])?;
        i += 8;
    }
    Ok(out)
}

fn simple_prefix(ts: &[Token<'_>]) -> bool {
    // A sequence of non-escaping local assignments. Excludes branches,
    // aliases, calls, closures, suspension and dynamic rebinding.
    let mut start = 0;
    for (i, t) in ts.iter().enumerate() {
        if t.k != Semi {
            continue;
        }
        if i < start + 3
            || !matches!(token(ts, start), Var(_))
            || !matches!(token(ts, start + 1), Assign | Update(_))
            || !ts[start + 2..i].iter().all(|x| {
                matches!(
                    x.k,
                    Var(_)
                        | Str(..)
                        | Num(_)
                        | Null
                        | True
                        | False
                        | Add
                        | Sub
                        | Mul
                        | Dot
                        | Ls
                        | Rs
                        | Comma
                        | Arrow
                )
            })
        {
            return false;
        }
        start = i + 1;
    }
    start == ts.len()
}

pub(in crate::compiler) fn plan<'a>(
    ts: Vec<Token<'a>>,
    plans: &mut Plans<'a>,
) -> Result<Vec<Token<'a>>> {
    if !ts.windows(2).any(|w| w[0].k == Function && w[1].k == Amp) {
        return Ok(ts);
    }
    let map = pairs(&ts)?;
    let mut forwards = Vec::new();
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < ts.len() {
        if ts[i].k == Lb {
            i = map[i] + 1;
            continue;
        }
        if ts[i].k != Function || token(&ts, i + 1) != Amp {
            i += 1;
            continue;
        }
        let id = name(token(&ts, i + 2))?;
        if token(&ts, i + 3) != Lp {
            return Err(fail());
        }
        let open = map[i + 3] + 1;
        if token(&ts, open) != Lb {
            return Err(fail());
        }
        let end = map[open];
        if end < open + 4 || ts[end - 1].k != Semi {
            return Err(fail());
        }
        let at = (open + 1..end)
            .find(|&j| ts[j].k == Return)
            .ok_or_else(fail)?;
        let prefix = &ts[open + 1..at];
        let params = &ts[i + 4..open - 1];
        match token(&ts, at + 1) {
            Var(n) if at + 3 == end && n != b"this" => {
                let root = if prefix.len() == 3
                    && word(prefix[0].k, b"global")
                    && prefix[1].k == Var(n)
                    && prefix[2].k == Semi
                {
                    Root::Global(n)
                } else if simple_prefix(prefix)
                    && !params.iter().any(|p| p.k == Amp)
                    && (params.iter().any(|p| p.k == Var(n))
                        || prefix
                            .windows(2)
                            .any(|w| w[0].k == Var(n) && w[1].k == Assign))
                {
                    Root::Local
                } else {
                    return Err(fail());
                };
                add(plans, (id, root), 64)?;
            }
            Name(target)
                if token(&ts, at + 2) == Lp && map[at + 2] + 2 == end && simple_prefix(prefix) =>
            {
                add(&mut forwards, (id, target), 64)?;
            }
            _ => return Err(fail()),
        }
        extend(&mut out, &ts[start..i + 1])?;
        start = i + 2;
        i = end + 1;
    }
    // Resolve forwarding functions independently of declaration order.
    while !forwards.is_empty() {
        let Some((i, root)) = forwards.iter().enumerate().find_map(|(i, (_, target))| {
            plans
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(target))
                .map(|(_, root)| (i, *root))
        }) else {
            return Err(fail());
        };
        let (id, _) = forwards.swap_remove(i);
        add(plans, (id, root), 64)?;
    }
    extend(&mut out, &ts[start..])?;
    Ok(out)
}

impl Parser<'_> {
    pub(in crate::compiler) fn returned_reference(&mut self, dst: usize, d: usize) -> Result<bool> {
        let t = self.cur();
        let Name(id) = t.k else { return Ok(false) };
        let Some(&(_, root)) = self
            .global_returns
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(id))
        else {
            return Ok(false);
        };
        if token(&self.ts, self.at + 1) != Lp {
            return Ok(false);
        }
        self.take();
        let value = self.call(id, d + 1, t.pos)?;
        match root {
            Root::Global(n) => {
                let root = self
                    .global_names
                    .iter()
                    .position(|&name| name == n)
                    .ok_or_else(fail)?;
                self.emit(I::BindGlobal { dst, root })?;
            }
            Root::Local => {
                self.emit(I::BindAlias { dst, src: value })?;
            }
        }
        self.emit(I::Clear { slot: value })?;
        Ok(true)
    }
}
