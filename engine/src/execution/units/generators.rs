//! Suspended PHP calls. The continuation owns its frame and the unfinished
//! blocks. Each pull runs up to one yield, including inside delegated loops.
use super::*;
pub(super) fn yields(t: &Tokens) -> bool {
    let mut i = 0;
    while i < t.len() {
        let prev = s(t, i.wrapping_sub(1));
        let member = matches!(prev, "::" | "->" | "?->");
        if !member && s(t, i) == "yield" {
            return true;
        }
        if !member && matches!(s(t, i), "function" | "class" | "trait") {
            if let Ok(j) = seek(&t[i..], "{") {
                i += j + 1;
                continue;
            }
        }
        if !member && s(t, i) == "fn" {
            while i < t.len() && !matches!(s(t, i), ";" | ",") {
                i += 1
            }
            continue;
        }
        if yields(&t[i].body) {
            return true;
        }
        i += 1;
    }
    false
}
type Pair = (V, V);
pub(super) enum Cursor {
    Array(std::vec::IntoIter<Pair>),
    Object(V, bool, bool),
}
impl Cursor {
    fn roots<'a>(&'a self, r: &mut Vec<&'a V>) {
        match self {
            Self::Array(it) => {
                for (k, v) in it.as_slice() {
                    r.push(k);
                    r.push(v)
                }
            }
            Self::Object(o, ..) => r.push(o),
        }
    }
}
enum Step {
    Block(Code, usize),
    Each(Cursor, Code, Code),
    Loop(Code, Code, Code),
    Delegate(Cursor, Code),
    Sent(Code),
    Catch(Code),
    Finally(Code),
}
pub(super) struct Generator {
    frame: Frame,
    stack: Vec<Step>,
    item: Option<Pair>,
    index: i64,
    count: usize,
    result: Option<V>,
}
impl Generator {
    pub(super) fn roots<'a>(&'a self, r: &mut Vec<&'a V>) {
        r.extend(self.frame.vars.values());
        r.extend(&self.frame.args);
        if let Some((k, v)) = &self.item {
            r.push(k);
            r.push(v)
        }
        if let Some(v) = &self.result {
            r.push(v)
        }
        for step in &self.stack {
            if let Step::Delegate(it, _) | Step::Each(it, _, _) = step {
                it.roots(r)
            }
        }
    }
}
impl Request {
    pub(super) fn generator(&mut self, frame: Frame, body: Code) -> R<V> {
        let id = self.heap.object().map_err(|_| "generator limit")?;
        self.objects.insert(id, "Generator".into());
        self.generators.insert(
            id,
            Generator {
                frame,
                stack: vec![Step::Block(body, 0)],
                item: None,
                index: -1,
                count: 0,
                result: None,
            },
        );
        Ok(V::Object(id))
    }
    pub(super) fn cursor(&mut self, mut source: V, delegate: bool) -> R<Cursor> {
        for _ in 0..32 {
            if let V::Array(_) = source {
                return Ok(Cursor::Array(values(&source)?.into_iter()));
            }
            let V::Object(id) = source else {
                return Err("expected iterable".into());
            };
            let name = self.objects.get(&id).ok_or("iterator object")?;
            if self.is_a(name, "IteratorAggregate") {
                source = self.dispatch(&Frame::default(), &source, "getIterator", vec![])?;
                continue;
            }
            if self.is_a(name, "Iterator") {
                return Ok(Cursor::Object(source, false, delegate));
            }
            return Err(format!("not iterable {name}"));
        }
        Err("recursive aggregate".into())
    }
    pub(super) fn pull(&mut self, cursor: &mut Cursor, sent: Option<V>) -> R<Option<Pair>> {
        self.work = self.work.checked_sub(1).ok_or("iterator work limit")?;
        match cursor {
            Cursor::Array(it) => Ok(it.next()),
            Cursor::Object(obj, started, delegate) => {
                let f = Frame::default();
                let generator = matches!(obj,V::Object(id) if self.generators.contains_key(id));
                if !*started {
                    *started = true;
                    if !(*delegate && generator) {
                        self.dispatch(&f, obj, "rewind", vec![])?;
                    }
                } else if let Some(value) = sent.filter(|_| generator) {
                    self.dispatch(&f, obj, "send", vec![value])?;
                } else {
                    self.dispatch(&f, obj, "next", vec![])?;
                }
                if !yes(&self.dispatch(&f, obj, "valid", vec![])?)? {
                    return Ok(None);
                }
                let v = self.dispatch(&f, obj, "current", vec![])?;
                let k = self.dispatch(&f, obj, "key", vec![])?;
                Ok(Some((k, v)))
            }
        }
    }
    pub(super) fn iterable_values(&mut self, v: V) -> R<Vec<Pair>> {
        if matches!(v, V::Array(_)) {
            return values(&v);
        }
        let mut it = self.cursor(v, false)?;
        let mut out = vec![];
        while let Some(row) = self.pull(&mut it, None)? {
            if out.len() >= 65536 {
                return Err("iteration size".into());
            }
            out.push(row)
        }
        Ok(out)
    }
    pub(super) fn bind_iteration(
        &mut self,
        f: &mut Frame,
        dest: &Tokens,
        (key, val): Pair,
    ) -> R<()> {
        let value = if let Ok(pos) = seek(dest, "=>") {
            self.assign(f, &dest[..pos], key)?;
            &dest[pos + 1..]
        } else {
            dest
        };
        if s(value, 0) == "&"
            && value.len() == 2
            && s(value, 1).starts_with('$')
            && matches!(val, V::Reference(_))
        {
            f.vars.insert(s(value, 1).into(), val);
            return Ok(());
        }
        self.assign(
            f,
            value,
            self.heap
                .dereference(&val)
                .map_err(|_| "iteration value")?
                .share(),
        )
    }
    pub(super) fn iterator_method(&mut self, id: ObjectId, name: &str, args: Vec<V>) -> R<V> {
        let name = name.to_ascii_lowercase();
        if let Some((items, pos)) = self.iterators.get_mut(&id) {
            if matches!(
                name.as_str(),
                "offsetget" | "offsetset" | "offsetexists" | "offsetunset"
            ) {
                let Some(V::Int(key)) = args.first() else {
                    return Err("integer offset required".into());
                };
                let item = items.get_mut(*key as usize);
                if name == "offsetexists" {
                    return Ok(V::Bool(item.is_some_and(|(_, v)| !matches!(v, V::Null))));
                }
                let (_, slot) = item.ok_or("offset out of range")?;
                if name == "offsetget" {
                    return Ok(slot.share());
                }
                *slot = if name == "offsetset" {
                    args.get(1).ok_or("offset value")?.share()
                } else {
                    V::Null
                };
                return Ok(V::Null);
            }
            return match name.as_str() {
                "rewind" => {
                    *pos = 0;
                    Ok(V::Null)
                }
                "next" => {
                    *pos = pos.saturating_add(1);
                    Ok(V::Null)
                }
                "valid" => Ok(V::Bool(*pos < items.len())),
                "key" => Ok(items.get(*pos).map_or(V::Null, |v| v.0.share())),
                "current" => Ok(items.get(*pos).map_or(V::Null, |v| v.1.share())),
                "count" => Ok(V::Int(items.len() as i64)),
                _ => Err(format!("iterator method {name}")),
            };
        }
        let mut g = self
            .generators
            .remove(&id)
            .ok_or("cannot resume a running generator")?;
        self.enter(1)?;
        let mut result = self.generator_method(&mut g, &name, args);
        if result.is_err() && self.thrown.is_some() {
            let pending = self.thrown.take();
            match self.gen_return(&mut g, V::Null) {
                Ok(()) => self.thrown = pending,
                Err(e) => result = Err(e),
            }
        }
        self.depth -= 1;
        self.generators.insert(id, g);
        result
    }
    fn generator_method(&mut self, g: &mut Generator, name: &str, args: Vec<V>) -> R<V> {
        if g.count == 0 && g.result.is_none() {
            self.resume(g, None)?
        }
        match name {
            "rewind" if g.count > 1 || g.count != 0 && g.result.is_some() => {
                Err("cannot rewind advanced generator".into())
            }
            "rewind" => Ok(V::Null),
            "valid" => Ok(V::Bool(g.item.is_some())),
            "key" => Ok(g.item.as_ref().map_or(V::Null, |p| p.0.share())),
            "current" => Ok(g.item.as_ref().map_or(V::Null, |p| p.1.share())),
            "throw" => {
                let value = args.into_iter().next().ok_or("expected throwable")?;
                if !self.is_a(&self.object_class(&value)?, "Throwable") {
                    return Err("expected throwable".into());
                }
                if let Some(Step::Delegate(Cursor::Object(V::Object(id), ..), _)) = g.stack.last() {
                    let id = *id;
                    if self.generators.contains_key(&id) {
                        match self.iterator_method(id, "throw", vec![value.share()]) {
                            Ok(v) => {
                                if let Some((key, val)) = self.generators[&id].item.as_ref() {
                                    g.item = Some((key.share(), val.share()));
                                    g.count += 1;
                                    return Ok(v);
                                }
                                self.resume(g, None)?;
                                return Ok(g.item.as_ref().map_or(V::Null, |p| p.1.share()));
                            }
                            Err(e) if self.thrown.is_none() => return Err(e),
                            Err(_) => {}
                        }
                    }
                }
                let exception = self.thrown.take().unwrap_or(value);
                self.gen_catch(g, exception)?;
                self.resume(g, None)?;
                Ok(g.item.as_ref().map_or(V::Null, |p| p.1.share()))
            }
            "next" | "send" => {
                if g.result.is_none() {
                    self.resume(g, args.into_iter().next())?;
                }
                Ok(if name == "next" {
                    V::Null
                } else {
                    g.item.as_ref().map_or(V::Null, |p| p.1.share())
                })
            }
            "getreturn" => g
                .result
                .as_ref()
                .map(V::share)
                .ok_or_else(|| "generator has not returned".into()),
            _ => Err(format!("unknown generator method {name}")),
        }
    }
    pub(super) fn close_generators(&mut self, shutdown: bool) -> R<()> {
        let mut ids: Vec<_> = self
            .generators
            .keys()
            .copied()
            .filter(|id| shutdown || !self.heap.is_live(*id))
            .collect();
        ids.sort_by_key(|id| {
            std::cmp::Reverse(self.heap.object_display_handle(*id).unwrap_or_default())
        });
        for id in ids {
            if let Some(mut g) = self.generators.remove(&id) {
                if g.result.is_none() {
                    self.gen_return(&mut g, V::Null)?
                }
            }
        }
        Ok(())
    }
    fn gen_return(&mut self, g: &mut Generator, value: V) -> R<()> {
        g.item = None;
        let mut result = value;
        while let Some(step) = g.stack.pop() {
            if let Step::Finally(body) = step {
                if let Flow::Return(v) = self.block(&mut g.frame, &body)? {
                    result = v
                }
            }
        }
        g.result = Some(result);
        g.frame = Frame::default();
        Ok(())
    }
    fn gen_catch(&mut self, g: &mut Generator, value: V) -> R<()> {
        let class = self.object_class(&value)?;
        g.item = None;
        while let Some(step) = g.stack.pop() {
            match step {
                Step::Catch(handlers) => {
                    for entry in handlers.chunks_exact(3) {
                        let clause = &entry[1].body;
                        let end = clause
                            .iter()
                            .position(|x| x.s().starts_with('$'))
                            .unwrap_or(clause.len());
                        if clause[..end]
                            .split(|v| v.s() == "|")
                            .any(|ty| self.is_a(&class, &g.frame.ctx.resolve(&spelling(ty))))
                        {
                            if end < clause.len() {
                                self.assign(&mut g.frame, &clause[end..], value)?
                            }
                            g.stack.push(Step::Block(entry[2].body.clone(), 0));
                            return Ok(());
                        }
                    }
                }
                Step::Finally(body) => {
                    if let Flow::Return(v) = self.block(&mut g.frame, &body)? {
                        return self.gen_return(g, v);
                    }
                }
                _ => {}
            }
        }
        self.thrown = Some(value);
        Err(format!("uncaught {class}"))
    }
    fn resume(&mut self, g: &mut Generator, mut sent: Option<V>) -> R<()> {
        loop {
            match self.run_steps(g, sent.take()) {
                Err(e) => {
                    if let Some(exception) = self.thrown.take() {
                        self.gen_catch(g, exception)?
                    } else {
                        return Err(e);
                    }
                }
                other => return other,
            }
        }
    }
    fn run_steps(&mut self, g: &mut Generator, mut sent: Option<V>) -> R<()> {
        g.item = None;
        while let Some(step) = g.stack.pop() {
            self.work = self.work.checked_sub(1).ok_or("generator work limit")?;
            if g.stack.len() > 256 {
                return Err("generator nesting".into());
            }
            let f = &mut g.frame;
            match step {
                Step::Catch(_) => continue,
                Step::Finally(body) => {
                    if let Flow::Return(v) = self.block(f, &body)? {
                        return self.gen_return(g, v);
                    }
                }
                Step::Sent(dest) if s(&dest, 0) == "return" => {
                    return self.gen_return(g, sent.take().unwrap_or(V::Null))
                }
                Step::Sent(dest) => {
                    if !dest.is_empty() {
                        self.assign(f, &dest, sent.take().unwrap_or(V::Null))?
                    }
                }
                Step::Delegate(mut cursor, dest) => {
                    if let Some(pair) = self.pull(&mut cursor, sent.take())? {
                        g.stack.push(Step::Delegate(cursor, dest));
                        g.item = Some(pair);
                        g.count += 1;
                        return Ok(());
                    }
                    if !dest.is_empty() {
                        let v = match cursor {
                            Cursor::Object(V::Object(id), ..) => self
                                .generators
                                .get(&id)
                                .and_then(|v| v.result.as_ref())
                                .map_or(V::Null, V::share),
                            _ => V::Null,
                        };
                        if s(&dest, 0) == "return" {
                            return self.gen_return(g, v);
                        }
                        self.assign(f, &dest, v)?
                    }
                }
                Step::Each(mut cursor, dest, body) => {
                    if let Some(pair) = self.pull(&mut cursor, None)? {
                        self.bind_iteration(f, &dest, pair)?;
                        g.stack.push(Step::Each(cursor, dest, body.clone()));
                        g.stack.push(Step::Block(body, 0))
                    }
                }
                Step::Loop(cond, step, body) => {
                    for item in parts(&step) {
                        self.eval(f, item)?;
                    }
                    if cond.is_empty() || yes(&self.eval(f, &cond)?)? {
                        g.stack.push(Step::Loop(cond, step, body.clone()));
                        g.stack.push(Step::Block(body, 0))
                    }
                }
                Step::Block(code, pos) => {
                    let a = &code[pos..];
                    if a.is_empty() {
                        continue;
                    }
                    let mut rest = |n| g.stack.push(Step::Block(code.clone(), pos + n));
                    match s(a, 0) {
                        ";" => {
                            rest(1);
                            continue;
                        }
                        "if" => {
                            let mut i = 0;
                            let mut selected = None;
                            loop {
                                if s(a, i) == "else" && s(a, i + 1) == "if" {
                                    i += 1
                                }
                                let run = selected.is_none()
                                    && (s(a, i) == "else"
                                        || yes(&self.eval(f, &at(a, i + 1)?.body)?)?);
                                i += if s(a, i) == "else" { 1 } else { 2 };
                                let (body, end) = statement_body(a, i)?;
                                if run {
                                    selected = Some(body)
                                }
                                i = end;
                                if !matches!(s(a, i), "elseif" | "else") {
                                    break;
                                }
                            }
                            rest(i);
                            if let Some(body) = selected {
                                g.stack.push(Step::Block(body, 0))
                            }
                            continue;
                        }
                        "foreach" | "while" | "for" => {
                            let h = at(a, 1)?.body.clone();
                            let (body, n) = statement_body(a, 2)?;
                            rest(n);
                            if s(a, 0) == "foreach" {
                                let j = seek(&h, "as")?;
                                let src = self.eval(f, &h[..j])?;
                                g.stack.push(Step::Each(
                                    self.cursor(src, false)?,
                                    h[j + 1..].into(),
                                    body,
                                ))
                            } else if s(a, 0) == "for" {
                                let clauses: Vec<_> = h.split(|x| x.s() == ";").collect();
                                let [init, cond, step] = clauses.as_slice() else {
                                    return Err("for clauses".into());
                                };
                                for op in parts(init) {
                                    self.eval(f, op)?;
                                }
                                if cond.is_empty() || yes(&self.eval(f, cond)?)? {
                                    g.stack.push(Step::Loop(
                                        (*cond).into(),
                                        (*step).into(),
                                        body.clone(),
                                    ));
                                    g.stack.push(Step::Block(body, 0))
                                }
                            } else {
                                g.stack.push(Step::Loop(h, Code::default(), body))
                            }
                            continue;
                        }
                        "try" => {
                            let mut n = 2;
                            while s(a, n) == "catch" && s(a, n + 2) == "{" {
                                n += 3
                            }
                            let catches: Code = a[2..n].into();
                            let cleanup = if s(a, n) == "finally" {
                                n += 2;
                                Some(at(a, n - 1)?.body.clone())
                            } else {
                                None
                            };
                            rest(n);
                            if let Some(body) = cleanup {
                                g.stack.push(Step::Finally(body))
                            }
                            if !catches.is_empty() {
                                g.stack.push(Step::Catch(catches))
                            }
                            g.stack.push(Step::Block(at(a, 1)?.body.clone(), 0));
                            continue;
                        }
                        _ => {}
                    }
                    let n = seek(a, ";")?;
                    let stmt = &a[..n];
                    rest(n + 1);
                    if let Ok(j) = seek(stmt, "yield") {
                        let dest: Code = if j == 0 {
                            Code::default()
                        } else if j == 1 && s(stmt, 0) == "return" {
                            stmt[..1].into()
                        } else if s(stmt, j - 1) == "=" {
                            stmt[..j - 1].into()
                        } else {
                            return Err("yield expression".into());
                        };
                        let body = &stmt[j + 1..];
                        if s(body, 0) == "from" {
                            let v = self.eval(f, &body[1..])?;
                            g.stack.push(Step::Delegate(self.cursor(v, true)?, dest));
                            continue;
                        }
                        let (k, expr) = if let Ok(split) = seek(body, "=>") {
                            let k = self.eval(f, &body[..split])?;
                            if let V::Int(n) = k {
                                g.index = g.index.max(n)
                            }
                            (k, &body[split + 1..])
                        } else {
                            g.index = g.index.checked_add(1).ok_or("generator key overflow")?;
                            (V::Int(g.index), body)
                        };
                        let v = if expr.is_empty() {
                            V::Null
                        } else {
                            self.eval(f, expr)?
                        };
                        g.item = Some((k, v));
                        g.count += 1;
                        if !dest.is_empty() {
                            g.stack.push(Step::Sent(dest))
                        }
                        return Ok(());
                    }
                    match self.block(f, &a[..=n])? {
                        Flow::Next => {}
                        Flow::Return(v) => return self.gen_return(g, v),
                        flow => {
                            while !matches!(g.stack.last(), Some(Step::Loop(..) | Step::Each(..))) {
                                if let Step::Finally(body) =
                                    g.stack.pop().ok_or("no enclosing loop")?
                                {
                                    self.block(f, &body)?;
                                }
                            }
                            if matches!(flow, Flow::Break) {
                                g.stack.pop();
                            }
                        }
                    }
                }
            }
        }
        self.gen_return(g, V::Null)
    }
}
pub(super) fn statement_body(a: &Tokens, i: usize) -> R<(Code, usize)> {
    if s(a, i) == "{" {
        return Ok((a[i].body.clone(), i + 1));
    }
    let n = i + seek(a.get(i..).ok_or("missing body")?, ";")?;
    Ok((a[i..=n].into(), n + 1))
}
