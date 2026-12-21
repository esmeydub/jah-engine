//! Bounded alternatives and single-byte repetitions for grouped patterns.
//! Branches carry independent capture offsets. Never backtrack without fuel.
use super::*;
enum Term {
    Bytes(Box<[bool; 256]>, usize, usize, bool, bool),
    Repeat(Vec<Vec<Term>>, bool),
    Start,
    End,
    Group(Vec<Vec<Term>>, usize, bool),
    Look(Vec<Vec<Term>>, bool),
}
struct Parse<'a> {
    p: &'a [u8],
    i: usize,
    n: usize,
    fold: bool,
    dotall: bool,
    names: Map<usize, String>,
}
impl Parse<'_> {
    fn eat(&mut self, b: u8) -> bool {
        if self.p.get(self.i) == Some(&b) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn num(&mut self) -> R<usize> {
        let mut n = 0;
        while let Some(&c) = self.p.get(self.i).filter(|x| x.is_ascii_digit()) {
            n = n * 10 + (c - b'0') as usize;
            if n > 4096 {
                return Err("pattern size".into());
            }
            self.i += 1
        }
        Ok(n)
    }
    fn parse(&mut self, depth: usize) -> R<Vec<Vec<Term>>> {
        if depth > 12 {
            return Err("pattern group depth".into());
        }
        let mut out = vec![];
        let mut seq = vec![];
        while self.i < self.p.len() && self.p[self.i] != b')' {
            if self.eat(b'|') {
                out.push(std::mem::take(&mut seq));
                continue;
            }
            if self.eat(b'^') {
                seq.push(Term::Start);
                continue;
            }
            if self.eat(b'$') {
                seq.push(Term::End);
                continue;
            }
            if self.eat(b'(') {
                let mut look = None;
                let id = if self.p[self.i..].starts_with(b"?P<")
                    || self.p[self.i..].starts_with(b"?<")
                {
                    self.i += if self.p[self.i + 1] == b'P' { 3 } else { 2 };
                    let start = self.i;
                    while self
                        .p
                        .get(self.i)
                        .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
                    {
                        self.i += 1
                    }
                    self.names.insert(
                        self.n + 1,
                        std::str::from_utf8(&self.p[start..self.i])
                            .map_err(|_| "group name")?
                            .into(),
                    );
                    if !self.eat(b'>') {
                        return Err("capture name".into());
                    }
                    self.n += 1;
                    if self.n > 12 {
                        return Err("capture limit".into());
                    }
                    self.n
                } else if self.eat(b'?') {
                    if self.eat(b'=') {
                        look = Some(true)
                    } else if self.eat(b'!') {
                        look = Some(false)
                    } else if !self.eat(b':') {
                        return Err("pattern group type".into());
                    }
                    0
                } else {
                    self.n += 1;
                    if self.n > 12 {
                        return Err("capture limit".into());
                    }
                    self.n
                };
                let branches = self.parse(depth + 1)?;
                if !self.eat(b')') {
                    return Err("open group".into());
                }
                if id == 0
                    && look.is_none()
                    && (self.p[self.i..].starts_with(b"*+") || self.p[self.i..].starts_with(b"++"))
                {
                    seq.push(Term::Repeat(branches, self.p[self.i] == b'+'));
                    self.i += 2;
                    continue;
                }
                let optional = self.eat(b'?');
                if optional && look.is_some() {
                    return Err("optional lookahead".into());
                }
                seq.push(if let Some(test) = look {
                    Term::Look(branches, test)
                } else {
                    Term::Group(branches, id, optional)
                });
                continue;
            }
            let mut table = Box::new([false; 256]);
            let class = self.eat(b'[');
            let invert = class && self.eat(b'^');
            if class {
                while self.i < self.p.len() && self.p[self.i] != b']' {
                    add(self.p, &mut self.i, &mut table, true)?;
                }
                if !self.eat(b']') {
                    return Err("open class".into());
                }
            } else if self.eat(b'.') {
                table.fill(true);
                table[10] = self.dotall
            } else {
                if b"*+?{}".contains(&self.p[self.i]) {
                    return Err("unsupported repetition".into());
                }
                add(self.p, &mut self.i, &mut table, false)?;
            }
            if self.fold {
                for i in 65..91 {
                    let yes = table[i] || table[i + 32];
                    table[i] = yes;
                    table[i + 32] = yes;
                }
            }
            if invert {
                for x in table.iter_mut() {
                    *x = !*x
                }
            }
            let (min, max) = if self.eat(b'*') {
                (0, usize::MAX)
            } else if self.eat(b'+') {
                (1, usize::MAX)
            } else if self.eat(b'?') {
                (0, 1)
            } else if self.eat(b'{') {
                let n = self.num()?;
                let m = if self.eat(b',') {
                    if self.p.get(self.i) == Some(&b'}') {
                        usize::MAX
                    } else {
                        self.num()?
                    }
                } else {
                    n
                };
                if m < n || !self.eat(b'}') {
                    return Err("invalid quantifier".into());
                }
                (n, m)
            } else {
                (1, 1)
            };
            let lazy = self.eat(b'?');
            let possessive = !lazy && self.eat(b'+');
            seq.push(Term::Bytes(table, min, max, lazy, possessive))
        }
        out.push(seq);
        Ok(out)
    }
}
#[derive(Clone, Copy, Default)]
struct State {
    pos: usize,
    spans: [Option<(usize, usize)>; 13],
}
fn branches(alts: &[Vec<Term>], s: &[u8], initial: State, work: &mut usize) -> R<Vec<State>> {
    let mut out = vec![];
    for seq in alts {
        let mut states = vec![initial];
        for term in seq {
            let mut next = vec![];
            for st in states {
                *work = work.checked_sub(1).ok_or("pattern budget")?;
                match term {
                    Term::Start if st.pos == 0 => next.push(st),
                    Term::End if st.pos == s.len() => next.push(st),
                    Term::Start | Term::End => {}
                    Term::Group(inner, id, optional) => {
                        for mut child in branches(inner, s, st, work)? {
                            if *id > 0 {
                                child.spans[*id] = Some((st.pos, child.pos))
                            }
                            next.push(child)
                        }
                        if *optional {
                            next.push(st)
                        }
                    }
                    Term::Repeat(inner, required) => {
                        let mut last = st;
                        loop {
                            let Some(step) = branches(inner, s, last, work)?.into_iter().next()
                            else {
                                break;
                            };
                            if step.pos == last.pos {
                                break;
                            }
                            last = step
                        }
                        if !required || last.pos != st.pos {
                            next.push(last)
                        }
                    }
                    Term::Look(inner, positive) => {
                        if !branches(inner, s, st, work)?.is_empty() == *positive {
                            next.push(st)
                        }
                    }
                    Term::Bytes(table, min, max, lazy, possessive) => {
                        let mut n = 0;
                        while n < *max && s.get(st.pos + n).is_some_and(|&b| table[b as usize]) {
                            n += 1
                        }
                        *work = work.checked_sub(n).ok_or("pattern work")?;
                        if n > 2048 {
                            return Err("pattern repetition budget".into());
                        }
                        for j in *min..=n {
                            next.push(State {
                                pos: st.pos + if *lazy { j } else { n - (j - min) },
                                ..st
                            });
                            if *possessive {
                                break;
                            }
                        }
                    }
                }
                if next.len() > 2048 {
                    return Err("pattern active states".into());
                }
            }
            states = next;
            if states.is_empty() {
                break;
            }
        }
        out.extend(states);
        if out.len() > 2048 {
            return Err("pattern alternatives".into());
        }
    }
    Ok(out)
}
pub(super) fn captures(raw: &str, input: &str, work: &mut usize) -> R<Vec<V>> {
    search(raw, input, work, None, None, &mut 0, &mut Map::new())
}
pub(in super::super) fn search(
    raw: &str,
    input: &str,
    work: &mut usize,
    split: Option<bool>,
    mut hits: Option<&mut Vec<(usize, usize, Vec<V>, Vec<i64>)>>,
    columns: &mut usize,
    names: &mut Map<usize, String>,
) -> R<Vec<V>> {
    let p = raw.trim_start().as_bytes();
    if !(3..=1024).contains(&p.len()) {
        return Err("grouped pattern domain".into());
    }
    let delimiter = match p[0] {
        b'{' => b'}',
        b'(' => b')',
        b'[' => b']',
        b'<' => b'>',
        x => x,
    };
    let end = p
        .iter()
        .rposition(|x| *x == delimiter)
        .filter(|i| *i > 0)
        .ok_or("pattern delimiter")?;
    let flags = &p[end + 1..];
    if !flags
        .iter()
        .all(|x| matches!(x, b'i' | b'D' | b'u' | b's' | b'x'))
    {
        return Err("pattern flags".into());
    }
    if !input.is_ascii() && (flags.contains(&b'u') || split.is_some() || hits.is_some()) {
        return Err("Unicode grouped pattern".into());
    }
    let mut compact = Vec::new();
    if flags.contains(&b'x') {
        let (mut class, mut comment, mut escape) = (false, false, false);
        for &b in &p[1..end] {
            if comment {
                comment = b != b'\n';
                continue;
            }
            if escape {
                escape = false
            } else if b == b'\\' {
                escape = true
            } else if b == b'[' {
                class = true
            } else if b == b']' {
                class = false
            } else if !class && b == b'#' {
                comment = true;
                continue;
            } else if !class && b.is_ascii_whitespace() {
                continue;
            }
            compact.push(b)
        }
    }
    let mut parser = Parse {
        p: if flags.contains(&b'x') {
            &compact
        } else {
            &p[1..end]
        },
        names: Map::new(),
        i: 0,
        n: 0,
        fold: flags.contains(&b'i'),
        dotall: flags.contains(&b's'),
    };
    let program = parser.parse(0)?;
    *names = parser.names;
    *columns = parser.n + 1;
    if parser.i != parser.p.len() {
        return Err("unmatched group".into());
    }
    let mut pieces = vec![];
    let mut start = 0;
    for pos in 0..=input.len() {
        if pos < start {
            continue;
        }
        if let Some(mut hit) = branches(
            &program,
            input.as_bytes(),
            State {
                pos,
                ..State::default()
            },
            work,
        )?
        .into_iter()
        .next()
        {
            hit.spans[0] = Some((pos, hit.pos));
            let last = hit.spans.iter().rposition(Option::is_some).unwrap_or(0);
            if let Some(capture) = split {
                if hit.pos == pos || pieces.len() > 8192 {
                    return Err("pattern split limit".into());
                }
                pieces.push(text(&input[start..pos])?);
                if capture {
                    for span in &hit.spans[1..=last] {
                        pieces.push(text(span.map_or("", |(a, b)| &input[a..b]))?)
                    }
                }
                start = hit.pos;
                continue;
            }
            let row = hit.spans[..=last]
                .iter()
                .map(|v| {
                    text(if let Some((a, b)) = *v {
                        input.get(a..b).ok_or("non-character match")?
                    } else {
                        ""
                    })
                })
                .collect::<R<Vec<_>>>()?;
            if let Some(out) = hits.as_mut() {
                if out.len() >= 4096 || hit.pos == pos {
                    return Err("callback pattern limit".into());
                }
                out.push((
                    pos,
                    hit.pos,
                    row,
                    hit.spans[..=last]
                        .iter()
                        .map(|v| v.map_or(-1, |(a, _)| a as i64))
                        .collect(),
                ));
                start = hit.pos;
                continue;
            }
            return Ok(row);
        }
    }
    if split.is_some() {
        pieces.push(text(&input[start..])?)
    }
    Ok(pieces)
}
