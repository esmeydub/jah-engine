//! Bounded byte patterns for URI escaping and token validation.
//! Reject constructs outside the supported grammar before matching.
pub(super) mod groups;
use super::*;
struct Atom {
    table: [bool; 256],
    min: usize,
    max: usize,
    negative: bool,
}
struct Pattern {
    start: bool,
    end: bool,
    choices: Vec<Vec<Atom>>,
}
fn byte(p: &[u8], i: &mut usize) -> R<u8> {
    let b = *p.get(*i).ok_or("incomplete pattern")?;
    *i += 1;
    if b != b'\\' {
        return Ok(b);
    }
    let b = *p.get(*i).ok_or("escape")?;
    *i += 1;
    match b {
        b'x' => {
            let h = p.get(*i..*i + 2).ok_or("hex")?;
            *i += 2;
            u8::from_str_radix(std::str::from_utf8(h).map_err(|_| "hex")?, 16)
                .map_err(|_| "hex".into())
        }
        b'r' => Ok(13),
        b'n' => Ok(10),
        b't' => Ok(9),
        b if b.is_ascii_alphanumeric() => Err("unsupported pattern escape".into()),
        _ => Ok(b),
    }
}
fn add(p: &[u8], i: &mut usize, table: &mut [bool; 256], class: bool) -> R<()> {
    let rem = &p[*i..];
    if rem.starts_with(br"\p{L}") || rem.starts_with(br"\p{N}") {
        for b in 0..=127u8 {
            if rem[3] == b'L' && b.is_ascii_alphabetic() || rem[3] == b'N' && b.is_ascii_digit() {
                table[b as usize] = true
            }
        }
        *i += 5;
        return Ok(());
    }
    if rem.starts_with(br"\S") {
        for v in 0..=255u8 {
            if !v.is_ascii_whitespace() && v != 11 {
                table[v as usize] = true
            }
        }
        *i += 2;
        return Ok(());
    }
    if rem.starts_with(br"\w")
        || rem.starts_with(br"\s")
        || rem.starts_with(br"\d")
        || rem.starts_with(br"\pL")
        || rem.starts_with(br"\pN")
    {
        for b in 0..=255u8 {
            if match rem[1] {
                b's' => b.is_ascii_whitespace() || b == 11,
                b'w' => b.is_ascii_alphanumeric() || b == b'_',
                b'd' => b.is_ascii_digit(),
                b'p' if rem[2] == b'N' => b.is_ascii_digit(),
                _ => b.is_ascii_alphabetic(),
            } {
                table[b as usize] = true
            }
        }
        *i += if rem[1] == b'p' { 3 } else { 2 };
        return Ok(());
    }
    let low = byte(p, i)?;
    let high = if class && p.get(*i) == Some(&b'-') && p.get(*i + 1) != Some(&b']') {
        *i += 1;
        byte(p, i)?
    } else {
        low
    };
    if low > high {
        return Err("pattern range".into());
    }
    table[low as usize..=high as usize].fill(true);
    Ok(())
}
impl Pattern {
    fn parse(p: &[u8]) -> R<Self> {
        if p.len() < 3 || p.len() > 1024 {
            return Err("pattern size".into());
        }
        let n = p
            .iter()
            .rposition(|&b| b == p[0])
            .filter(|&i| i > 0)
            .ok_or("pattern delimiter")?;
        let flags = &p[n + 1..];
        if !flags.iter().all(|x| matches!(x, b'D' | b'i' | b'u' | b's')) {
            return Err("pattern flags".into());
        }
        let mut p = &p[1..n];
        let absolute = p.starts_with(br"\A");
        let start = absolute || p.starts_with(b"^");
        if start {
            p = &p[1 + usize::from(absolute)..]
        }
        let strict = p.ends_with(br"\z");
        let end = strict || p.ends_with(b"$");
        if end {
            p = &p[..p.len() - 1 - usize::from(strict)]
        }
        if p.starts_with(b"(?:") && p.ends_with(b")") {
            p = &p[3..p.len() - 1]
        }
        let mut choices = Vec::new();
        let mut seq = Vec::new();
        let mut i = 0;
        while i < p.len() {
            if p[i] == b'|' {
                choices.push(std::mem::take(&mut seq));
                i += 1;
                continue;
            }
            let negative = p[i..].starts_with(b"(?!");
            if negative {
                i += 3
            }
            let mut table = [false; 256];
            if p.get(i) == Some(&b'[') {
                i += 1;
                let invert = p.get(i) == Some(&b'^');
                i += usize::from(invert);
                if p.get(i) == Some(&b']') {
                    table[b']' as usize] = true;
                    i += 1;
                }
                while i < p.len() && p[i] != b']' {
                    add(p, &mut i, &mut table, true)?;
                }
                if i >= p.len() {
                    return Err("open pattern class".into());
                }
                i += 1;
                if flags.contains(&b'i') {
                    for b in b'A'..=b'Z' {
                        let a = b as usize;
                        let c = a + 32;
                        table[a] |= table[c];
                        table[c] = table[a];
                    }
                }
                if invert {
                    for b in &mut table {
                        *b = !*b
                    }
                }
            } else {
                if p.get(i) == Some(&b'.') {
                    table.fill(true);
                    table[10] = flags.contains(&b's');
                    i += 1;
                } else if p.get(i).is_none_or(|b| b"(){}*?+.$^".contains(b)) {
                    return Err("pattern group unsupported".into());
                } else {
                    add(p, &mut i, &mut table, false)?;
                }
                if flags.contains(&b'i') {
                    for j in 65..91 {
                        let yes = table[j] || table[j + 32];
                        table[j] = yes;
                        table[j + 32] = yes;
                    }
                }
            }
            let (min, max) = match p.get(i) {
                Some(b'+') => {
                    i += 1;
                    (1, usize::MAX)
                }
                Some(b'*') => {
                    i += 1;
                    (0, usize::MAX)
                }
                Some(b'?') => {
                    i += 1;
                    (0, 1)
                }
                Some(b'{') => {
                    i += 1;
                    let mut num = 0;
                    while i < p.len() && p[i].is_ascii_digit() {
                        num = num * 10 + (p[i] - b'0') as usize;
                        i += 1;
                        if num > 4096 {
                            return Err("pattern repetition".into());
                        }
                    }
                    if p.get(i) != Some(&b'}') {
                        return Err("pattern repetition".into());
                    }
                    i += 1;
                    (num, num)
                }
                _ => (1, 1),
            };
            if negative {
                if p.get(i) != Some(&b')') {
                    return Err("pattern lookahead".into());
                }
                i += 1
            }
            seq.push(Atom {
                table,
                min,
                max,
                negative,
            });
        }
        choices.push(seq);
        if choices.iter().any(|a| {
            a.is_empty()
                || a.windows(2).any(|v| {
                    v[0].max != v[0].min
                        && (v[1].negative
                            || v[1].min == 0
                            || v[0]
                                .table
                                .iter()
                                .zip(v[1].table.iter())
                                .any(|(a, b)| *a && *b))
                })
        }) {
            return Err("unsupported repetition".into());
        }
        Ok(Self {
            start,
            end,
            choices,
        })
    }
    fn find(&self, v: &[u8], from: usize, work: &mut usize) -> R<Option<(usize, usize)>> {
        for i in from..=v.len() {
            if self.start && i > 0 {
                break;
            }
            'alt: for alt in &self.choices {
                let mut j = i;
                for a in alt {
                    let mut n = 0;
                    while n < a.max && j + n < v.len() && a.table[v[j + n] as usize] {
                        n += 1
                    }
                    *work = work.checked_sub(n + 1).ok_or("pattern work")?;
                    if (n < a.min) != a.negative {
                        continue 'alt;
                    }
                    if !a.negative {
                        j += n
                    }
                }
                if !self.end || j == v.len() {
                    return Ok(Some((i, j)));
                }
            }
        }
        Ok(None)
    }
}
impl Request {
    pub(super) fn first_match(&mut self, raw: &str, subject: &str) -> R<Vec<V>> {
        match Pattern::parse(raw.as_bytes()) {
            Ok(p) => p
                .find(subject.as_bytes(), 0, &mut self.work)?
                .into_iter()
                .map(|(i, j)| text(subject.get(i..j).ok_or("character boundary")?))
                .collect(),
            Err(_) => groups::captures(raw, subject, &mut self.work),
        }
    }
    pub(super) fn matches_all(&mut self, raw: &str, input: &str) -> R<V> {
        let bytes = raw.as_bytes();
        if bytes.len() < 3 || bytes.len() > 1024 {
            return Err("pattern size".into());
        }
        let delim = bytes[0];
        let mut alternatives = Vec::new();
        // Keep per-branch anchors local when expanding non-capturing alternatives.
        let mut tail = &bytes[1..];
        while tail.starts_with(b"(?:") {
            let Some(stop) = tail.windows(2).position(|w| w == b")|") else {
                break;
            };
            if stop < 3 || tail[3..stop].iter().any(|b| b"()|".contains(b)) {
                return Err("nested group".into());
            }
            let mut p = vec![delim];
            p.extend(&tail[3..stop]);
            p.push(delim);
            alternatives.push(Pattern::parse(&p)?);
            tail = &tail[stop + 2..];
        }
        let mut final_branch = vec![delim];
        final_branch.extend(tail);
        alternatives.push(Pattern::parse(&final_branch)?);
        let mut result = self.array();
        let mut offset = 0;
        loop {
            let mut first: Option<(usize, usize)> = None;
            for p in &alternatives {
                if let Some((a, b)) = p.find(input.as_bytes(), offset, &mut self.work)? {
                    if first.is_none_or(|x| a < x.0) {
                        first = Some((a, b))
                    }
                }
            }
            let Some((a, b)) = first else { break };
            if a == b {
                return Err("empty pattern match".into());
            }
            result
                .append(text(input.get(a..b).ok_or("pattern encoding")?)?)
                .map_err(|_| "match count")?;
            offset = b;
        }
        Ok(V::Array(result))
    }
    pub(super) fn replace_literal(&mut self, args: &[V], limit: i64) -> R<V> {
        let limit = usize::try_from(limit).unwrap_or(usize::MAX);
        if limit == 0 {
            return Ok(args[2].share());
        }
        let pattern = string(&args[0])?;
        let replacement = string(&args[1])?;
        if replacement.contains('\\') {
            return Err("escaped replacement unsupported".into());
        }
        let input = string(&args[2])?;
        if (pattern.contains(r"\pN") || pattern.contains(r"\pL")) && !input.is_ascii() {
            return Err("non-ASCII character property".into());
        }
        let mut raw = pattern.as_bytes().to_vec();
        // A terminal optional group of plain literal bytes can be
        // represented as two ordered alternatives for a literal replacement.
        if raw.len() >= 6 && raw.ends_with(&[b')', b'?', b'$', raw[0]]) {
            let open = raw.iter().position(|&b| b == b'(').ok_or("invalid group")?;
            if open == 0 {
                return Err("delimiter".into());
            }
            let suffix = &raw[open + 1..raw.len() - 4];
            if suffix.iter().any(|b| b"()|?^$+.*[]{}\\\\".contains(b))
                || raw[..open].contains(&b'|')
            {
                return Err("optional group".into());
            }
            let mut choices = raw[..open].to_vec();
            choices.extend(suffix);
            choices.push(b'|');
            choices.extend(&raw[1 + usize::from(raw[1] == b'^')..open]);
            choices.extend([b'$', raw[0]]);
            raw = choices;
        }
        let Some(pat) = Pattern::parse(&raw)
            .ok()
            .filter(|_| !replacement.contains('$'))
        else {
            let mut hits = vec![];
            groups::search(
                &pattern,
                &input,
                &mut self.work,
                None,
                Some(&mut hits),
                &mut 0,
                &mut Map::new(),
            )?;
            let mut out = String::new();
            let mut start = 0;
            for (i, j, groups, _) in hits.into_iter().take(limit) {
                out.push_str(&input[start..i]);
                let mut it = replacement.chars().peekable();
                while let Some(ch) = it.next() {
                    if ch == '$' && it.peek().is_some_and(|c| c.is_ascii_digit()) {
                        let mut index = it.next().and_then(|c| c.to_digit(10)).ok_or("capture")?;
                        if let Some(n) = it.peek().and_then(|c| c.to_digit(10)) {
                            it.next();
                            index = index * 10 + n
                        }
                        if let Some(v) = groups.get(index as usize) {
                            out.push_str(&string(v)?)
                        }
                    } else {
                        out.push(ch)
                    }
                    if out.len() > OUTPUT_LIMIT {
                        return Err("replacement limit".into());
                    }
                }
                if out.len() > OUTPUT_LIMIT {
                    return Err("replacement limit".into());
                }
                start = j;
            }
            out.push_str(&input[start..]);
            return text(&out);
        };
        let mut out = String::new();
        let mut from = 0;
        for _ in 0..limit {
            let Some((i, j)) = pat.find(input.as_bytes(), from, &mut self.work)? else { break };
            if i == j {
                return Err("zero-length pattern".into());
            }
            out.push_str(input.get(from..i).ok_or("UTF-8 boundary")?);
            if out.len() + replacement.len() > OUTPUT_LIMIT {
                return Err("replacement limit".into());
            }
            out.push_str(&replacement);
            from = j;
        }
        out.push_str(input.get(from..).ok_or("UTF-8 boundary")?);
        text(&out)
    }
    pub(super) fn pattern(&mut self, args: &[V], replace: bool) -> R<V> {
        let Some(V::Bytes(raw)) = args.first() else {
            return Err("pattern expected".into());
        };
        let input = string(args.get(if replace { 2 } else { 1 }).ok_or("subject")?)?;
        if !replace {
            if let Ok(p) = Pattern::parse(raw.as_bytes()) {
                return Ok(V::Int(i64::from(
                    p.find(input.as_bytes(), 0, &mut self.work)?.is_some(),
                )));
            }
            return Ok(V::Int(i64::from(
                !self
                    .first_match(
                        std::str::from_utf8(raw.as_bytes()).map_err(|_| "pattern encoding")?,
                        &input,
                    )?
                    .is_empty(),
            )));
        }
        let Ok(pat) = Pattern::parse(raw.as_bytes()) else {
            let mut hits = vec![];
            groups::search(
                &string(&args[0])?,
                &input,
                &mut self.work,
                None,
                Some(&mut hits),
                &mut 0,
                &mut Map::new(),
            )?;
            let mut out = String::new();
            let mut start = 0;
            for (i, j, row, _) in hits {
                let value = self.list(&row)?;
                out.push_str(&input[start..i]);
                out.push_str(&string(&self.invoke(&args[1], vec![value])?)?);
                if out.len() > OUTPUT_LIMIT {
                    return Err("callback replacement limit".into());
                }
                start = j;
            }
            out.push_str(&input[start..]);
            return text(&out);
        };
        let mut out = String::new();
        let mut from = 0;
        while let Some((i, j)) = pat.find(input.as_bytes(), from, &mut self.work)? {
            if i == j {
                return Err("empty callback match".into());
            }
            out.push_str(input.get(from..i).ok_or("character boundary")?);
            let value = self.list(&[text(input.get(i..j).ok_or("match encoding")?)?])?;
            out.push_str(&string(&self.invoke(&args[1], vec![value])?)?);
            if out.len() > OUTPUT_LIMIT {
                return Err("replacement limit".into());
            }
            from = j;
        }
        out.push_str(&input[from..]);
        text(&out)
    }
}

// A required literal at the start of every branch can rule out a match
// before entering a recursive pattern. Only apply this to non-nullable
// prefixes. Nested alternatives and escaped delimiters are not top-level.
pub(super) fn excludes(pattern: &str, subject: &str) -> bool {
    let b = pattern.as_bytes();
    if b.len() < 3 {
        return false;
    }
    let Some(end) = b.iter().rposition(|x| *x == b[0]) else {
        return false;
    };
    if end == 0 || !b[end + 1..].iter().all(|x| matches!(x, b'x' | b'D')) {
        return false;
    }
    let extended = b[end + 1..].contains(&b'x');
    let mut i = 1;
    let mut branch = true;
    let mut depth = 0;
    let mut class = false;
    while i < end {
        let c = b[i];
        i += 1;
        if extended && !class && c.is_ascii_whitespace() {
            continue;
        }
        if c == b'\\' {
            if i >= end {
                return false;
            }
            let next = b[i];
            i += 1;
            if branch {
                if next.is_ascii_alphanumeric() || subject.as_bytes().contains(&next) {
                    return false;
                }
                if extended {
                    while i < end && b[i].is_ascii_whitespace() {
                        i += 1
                    }
                }
                if i < end && matches!(b[i], b'?' | b'*' | b'{') {
                    return false;
                }
                branch = false;
            }
            continue;
        }
        if branch {
            return false;
        }
        if class {
            class = c != b']';
            continue;
        }
        match c {
            b'[' => class = true,
            b'(' => depth += 1,
            b')' => {
                if depth == 0 {
                    return false;
                }
                depth -= 1
            }
            b'|' if depth == 0 => branch = true,
            b'#' if extended => return false,
            _ => {}
        }
    }
    !branch && !class && depth == 0
}
