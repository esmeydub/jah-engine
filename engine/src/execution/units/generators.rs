//! Suspended PHP calls. The continuation owns its frame and the unfinished
//! blocks. Each pull runs up to one yield, including inside delegated loops.
use super::*;

mod lifecycle;
mod cursor_snapshot;
mod fiber_iterator;
pub(super) mod fiber_bridge;
pub(super) fn yields(t: &Tokens) -> bool {
    let mut i = 0;
    while i < t.len() {
        let word = t[i].s();
        if matches!(word, "yield" | "function" | "class" | "trait" | "fn")
            && !matches!(s(t, i.wrapping_sub(1)), "::" | "->" | "?->")
        {
            match word {
                "yield" => return true,
                "fn" => {
                    while i < t.len() && !matches!(s(t, i), ";" | ",") {
                        i += 1;
                    }
                    continue;
                }
                _ => {
                    if let Ok(j) = seek(&t[i..], "{") {
                        i += j + 1;
                        continue;
                    }
                }
            }
        }
        let nested = t[i].body();
        if !nested.is_empty() && yields(nested) {
            return true;
        }
        i += 1;
    }
    false
}
type Pair = (V, V);
pub(super) enum Cursor {
    Array(std::vec::IntoIter<Pair>),
    Object(V, bool, bool, bool, CursorActivation),
    Properties(Box<property_iteration::PropertyCursor>),
    Map(object_map_store::Cursor),
}
#[derive(Default)]
pub(super) enum CursorActivation {
    #[default]
    Idle,
    Generator(Box<fiber_bridge::Pending>),
    Iterator(Box<fiber_iterator::Pending>),
}

impl CursorActivation {
    fn roots<'a>(&'a self, roots: &mut Vec<&'a V>) {
        match self {
            Self::Idle => {}
            Self::Generator(pending) => pending.roots(roots),
            Self::Iterator(pending) => pending.roots(roots),
        }
    }
}

impl Cursor {
    pub(super) fn roots<'a>(&'a self, r: &mut Vec<&'a V>) {
        match self {
            Self::Array(it) => {
                for (k, v) in it.as_slice() {
                    r.push(k);
                    r.push(v)
                }
            }
            Self::Object(o, _, _, _, pending) => {
                r.push(o);
                pending.roots(r);
            }
            Self::Map(cursor) => r.push(&cursor.owner),
            Self::Properties(cursor) => cursor.roots(r),
        }
    }
}
enum Step {
    Block(Code, usize),
    Each(Cursor, Code, Code, T),
    Loop(Code, Code, Code),
    Delegate(Cursor, Code),
    Sent(Code),
    FiberDelivery(fibers::Delivery),
    FiberCall(Box<fiber_calls::Pending>),
    GeneratorCall(Box<fiber_bridge::Pending>),
    Expression(generator_expressions::Resume),
    DelegatedExpression(Cursor, generator_expressions::Resume),
    Catch(Code),
    Finally(Code),
    ReRaise(V),
    FinishReturn(V),
}
pub(super) struct Generator {
    pub(super) frame: Frame,
    stack: Vec<Step>,
    pub(super) item: Option<Pair>,
    index: i64,
    count: usize,
    pub(super) result: Option<V>,
    pub(super) implicit_result: bool,
    aborted: bool,
    pub(super) fiber_trace_args: Option<Rc<[V]>>,
    pub(super) yields_reference: bool,
    trace_args: Option<Rc<[V]>>,
    fiber_owner: Option<ObjectId>,
    fiber_pause: Option<V>,
}
impl Generator {
    pub(super) fn fiber(frame: Frame, body: Code, trace_args: Rc<[V]>) -> Self {
        Self { frame, stack: vec![Step::Block(body, 0)], item: None, index: -1, count: 0, result: None, implicit_result: false, aborted: false, fiber_trace_args: Some(trace_args), yields_reference: false, trace_args: None, fiber_owner: None, fiber_pause: None }
    }

    fn pause_in_fiber(&mut self, value: V) {
        if self.fiber_owner.is_some() {
            self.fiber_pause = Some(value);
        } else {
            self.item = Some((V::Null, value));
            self.count += 1;
        }
    }

    pub(super) fn needs_close(&self) -> bool {
        self.result.is_none() && self.stack.iter().any(|step| matches!(step, Step::Finally(_)))
    }

    pub(super) fn roots<'a>(&'a self, r: &mut Vec<&'a V>) {
        r.extend(self.frame.vars.values());
        r.extend(self.frame.args.iter());
        r.extend(self.frame.declared_constants.values());
        if let Some(args) = &self.trace_args {
            r.extend(args.iter());
        }
        if let Some(args) = &self.fiber_trace_args {
            r.extend(args.iter());
        }
        if let Some((k, v)) = &self.item {
            r.push(k);
            r.push(v)
        }
        r.extend(self.fiber_pause.iter());
        if let Some(v) = &self.result {
            r.push(v)
        }
        for step in &self.stack {
            match step {
                Step::Delegate(it, _) | Step::Each(it, ..) => it.roots(r),
                Step::FiberDelivery(delivery) => delivery.roots(r),
                Step::FiberCall(call) => call.roots(r),
                Step::GeneratorCall(call) => call.roots(r),
                Step::ReRaise(value) | Step::FinishReturn(value) => r.push(value),
                Step::Expression(resume) => resume.roots(r),
                Step::DelegatedExpression(it, resume) => {
                    it.roots(r);
                    resume.roots(r);
                }
                _ => {}
            }
        }
    }
}
impl Request {
    pub(super) fn generator(&mut self, frame: Frame, body: Code) -> R<V> {
        let id = self.heap.object().map_err(|_| "generator limit")?;
        self.objects.insert(id, "Generator".into());
        let yields_reference = frame.ctx.returns_ref;
        self.generators.insert(
            id,
            Generator {
                frame,
                stack: vec![Step::Block(body, 0)],
                item: None,
                index: -1,
                count: 0,
                result: None,
                implicit_result: false,
                aborted: false,
                fiber_trace_args: None,
                yields_reference,
                trace_args: self.call_trace.current_args(),
                fiber_owner: None,
                fiber_pause: None,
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
            if self.object_maps.contains_key(&id) {
                return self.object_map_cursor(id, false);
            }
            let name = self.objects.get(&id).ok_or("iterator object")?;
            if self.is_a(name, "IteratorAggregate") {
                let class = name.clone();
                source = self.dispatch(&Frame::default(), &source, "getIterator", vec![])?;
                if !matches!(source, V::Object(_)) {
                    let message = format!("Objects returned by {class}::getIterator() must be traversable or implement interface Iterator");
                    self.thrown = Some(self.new_object("Exception", vec![text(&message)?])?);
                    return Err(message);
                }
                continue;
            }
            if self.is_a(name, "Iterator") {
                if !delegate && self.generators.get(&id).is_some_and(|generator| generator.result.is_some()) {
                    return self.native_exception("Exception", "Cannot traverse an already closed generator".into());
                }
                return Ok(Cursor::Object(source, false, delegate, false, CursorActivation::Idle));
            }
            if !delegate && (name == "stdClass" || self.classes.contains_key(&name.to_ascii_lowercase())) {
                let props = self.mangled_object_vars(&Frame::default(), id, false)?;
                return Ok(Cursor::Array(values(&props)?.into_iter()));
            }
            return Err(format!("not iterable {name}"));
        }
        Err("recursive aggregate".into())
    }
    pub(super) fn pull_foreach(&mut self, frame: &Frame, keyword: &T, cursor: &mut Cursor) -> R<Option<Pair>> {
        if !matches!(cursor, Cursor::Object(V::Object(id), ..) if self.generators.contains_key(id)) {
            return self.pull(cursor, None);
        }
        let previous = self.call_trace.location(frame, keyword);
        let result = self.pull(cursor, None);
        self.call_trace.site = previous;
        result
    }

    pub(super) fn pull(&mut self, cursor: &mut Cursor, sent: Option<V>) -> R<Option<Pair>> {
        self.work = self.work.checked_sub(1).ok_or("iterator work limit")?;
        match cursor {
            Cursor::Array(it) => Ok(it.next()),
            Cursor::Properties(cursor) => self.pull_property(cursor),
            Cursor::Map(cursor) => self.pull_object_map(cursor),
            Cursor::Object(obj, started, delegate, reference, _) => {
                let obj = &*obj;
                let backing_iterator = match obj {
                    V::Object(iterator) if *reference => Some(*iterator),
                    _ => None,
                };
                let generator = matches!(obj,V::Object(id) if self.generators.contains_key(id));
                let call = |request: &mut Self, name, args| {
                    if let V::Object(id) = obj {
                        if generator {
                            return request.iterator_method_at(*id,name,args,false);
                        }
                    }
                    request.dispatch(&Frame::default(),obj,name,args)
                };
                if !*started {
                    *started = true;
                    if !(*delegate && generator) {
                        call(self,"rewind",vec![])?;
                    }
                } else if let Some(value) = sent.filter(|_| generator) {
                    call(self,"send",vec![value])?;
                } else {
                    call(self,"next",vec![])?;
                }
                if let V::Object(id) = obj {
                    if generator && !*reference {
                        if let Some(snapshot) = self.generator_cursor_snapshot(*id)? {
                            return Ok(snapshot);
                        }
                    }
                }
                if !yes(&call(self,"valid",vec![])?)? {
                    return Ok(None);
                }
                let v = if let Some(iterator) = backing_iterator {
                    self.object_iterator_current(iterator, true)?
                } else {
                    call(self,"current",vec![])?
                };
                let k = call(self,"key",vec![])?;
                Ok(Some((k, v)))
            }
        }
    }
    pub(super) fn unpack_values(&mut self, v: V, context: &str) -> R<Vec<Pair>> {
        if matches!(v, V::Array(_)) {
            return values(&v);
        }
        let traversable = matches!(v,V::Object(_))
            && self.is_a(&self.object_class(&v)?, "Traversable");
        if !traversable {
            let actual = self.value_type(&v)?;
            let class = if context == "argument" || matches!(v,V::Object(_)) { "TypeError" } else { "Error" };
            return self.native_exception(class,format!("Only arrays and Traversables can be unpacked, {actual} given"));
        }
        let mut it = self.cursor(v, false)?;
        let mut out = vec![];
        while let Some(row) = self.pull(&mut it, None)? {
            if out.len() >= 65536 {
                return Err("iteration size".into());
            }
            if !matches!(row.0, V::Int(_) | V::Bytes(_)) {
                return self.raise_error(format!("Keys must be of type int|string during {context} unpacking"));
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
        if let ("&", V::Reference(reference)) = (s(value, 0), &val) {
            return self.assign_list_reference(f, &value[1..], *reference);
        }
        if destructuring::pattern(value).is_some() && destructuring::references(value) {
            return self.destructure(f, value, &mut val.share(), 0);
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
        self.iterator_method_at(id,name,args,true)
    }
    fn iterator_method_at(&mut self, id: ObjectId, method: &str, args: Vec<V>, external: bool) -> R<V> {
        let name = method.to_ascii_lowercase();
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
        let Some(generator) = self.generators.get(&id) else {
            return self.generator_native_error(id, method, &args, external, "Error",
                "Cannot resume an already running generator".into());
        };
        if let Some((class, message)) = self.generator_precondition(generator, &name, &args)? {
            return self.generator_native_error(id, method, &args, external, class, message);
        }
        if generator.fiber_owner.is_some() {
            if generator.count > 0 {
                match name.as_str() {
                    "current" => return Ok(generator.item.as_ref().map_or(V::Null, |pair| pair.1.share())),
                    "key" => return Ok(generator.item.as_ref().map_or(V::Null, |pair| pair.0.share())),
                    "valid" => return Ok(V::Bool(generator.item.is_some())),
                    "rewind" => return self.generator_native_error(id, method, &args, external, "Exception",
                        "Cannot rewind a generator that was already run".into()),
                    "getreturn" => return self.generator_native_error(id, method, &args, external, "Exception",
                        "Cannot get return value of a generator that hasn't returned".into()),
                    _ => {}
                }
            }
            return self.generator_native_error(id, method, &args, external, "Error",
                "Cannot resume an already running generator".into());
        }
        let mut g = self.generators.remove(&id).ok_or("generator resume state")?;
        let update = self.enter(1);
        if let Err(error) = update {
            self.generators.insert(id,g);
            return Err(error);
        }
        let mut result = self.drive_generator(&mut g,id,method,&name,args,external);
        if result.is_err() && self.thrown.is_some() {
            g.aborted = true;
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
    fn generator_precondition(
        &self, state: &Generator, method: &str, args: &[V],
    ) -> R<Option<(&'static str, String)>> {
        let accepts_one = matches!(method, "send" | "throw");
        let expected = usize::from(accepts_one);
        if args.len() != expected {
            let label = if method == "getreturn" { "getReturn" } else { method };
            let arity = if accepts_one { "exactly 1 argument" } else { "exactly 0 arguments" };
            return Ok(Some(("ArgumentCountError", format!(
                "Generator::{label}() expects {arity}, {} given", args.len(),
            ))));
        }
        if method == "rewind" && (state.count > 1 || state.count != 0 && state.result.is_some()) {
            return Ok(Some(("Exception", "Cannot rewind a generator that was already run".into())));
        }
        if method == "throw" && matches!(args, [value] if !self.object_class(value).is_ok_and(|name| self.is_a(&name, "Throwable"))) {
            let value = self.value_type(&args[0])?;
            return Ok(Some(("TypeError", format!(
                "Generator::throw(): Argument #1 ($exception) must be of type Throwable, {value} given",
            ))));
        }
        Ok(None)
    }

    fn generator_native_error<T>(
        &mut self, id: ObjectId, method: &str, args: &[V], external: bool,
        class: &str, message: String,
    ) -> R<T> {
        if !external {
            return self.native_exception(class, message);
        }
        let mut native = Context::default();
        native.class = "Generator".into();
        native.function = method.into();
        let trace = args.iter().map(V::share).collect();
        self.call_trace.enter(&native, Some(id), trace)?;
        let result = self.native_exception(class, message);
        self.call_trace.leave();
        result
    }

    fn drive_generator(&mut self,generator:&mut Generator,id:ObjectId,method:&str,name:&str,args:Vec<V>,external:bool) -> R<V> {
        let trace = if external { args.iter().map(V::share).collect() } else { Rc::default() };
        self.with_generator_frame(generator, id, method, trace, external, |request, generator| {
            request.generator_method(generator, name, args)
        })
    }

    fn with_generator_frame<T>(
        &mut self, generator: &mut Generator, id: ObjectId, method: &str,
        trace_arguments: Rc<[V]>, external: bool,
        operation: impl FnOnce(&mut Self, &mut Generator) -> R<T>,
    ) -> R<T> {
        let saved = self.call_trace.site;
        let result = (|| {
            if external {
                let mut native = Context::default();
                native.class = "Generator".into();
                native.function = method.into();
                self.call_trace.enter(&native,Some(id),trace_arguments)?;
                self.call_trace.site = None;
            }
            let result = (|| {
                if generator.result.is_some() {
                    return operation(self, generator);
                }
                let trace = generator.trace_args.clone().unwrap_or_default();
                let receiver = generator.frame.vars.get("$this").and_then(|value| {
                    if let V::Object(id) = value { Some(*id) } else { None }
                });
                self.call_trace.enter(&generator.frame.ctx,receiver,trace)?;
                let result = operation(self, generator);
                self.call_trace.leave();
                result
            })();
            if external {
                self.call_trace.leave();
            }
            result
        })();
        self.call_trace.site = saved;
        result
    }

    fn generator_method(&mut self, g: &mut Generator, name: &str, args: Vec<V>) -> R<V> {
        if g.count == 0 && g.result.is_none() {
            self.resume(g, None)?
        }
        match name {
            "rewind" if g.count > 1 || g.count != 0 && g.result.is_some() => {
                self.native_exception("Exception","Cannot rewind a generator that was already run".into())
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
                if let Some(
                    Step::Delegate(Cursor::Object(V::Object(id), ..), _)
                    | Step::DelegatedExpression(Cursor::Object(V::Object(id), ..), _)
                ) = g.stack.last() {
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
            "getreturn" => match &g.result {
                Some(value) if !g.aborted => Ok(value.share()),
                _ => self.native_exception("Exception","Cannot get return value of a generator that hasn't returned".into()),
            },
            _ => Err(format!("unknown generator method {name}")),
        }
    }
    pub(super) fn gen_catch(&mut self, g: &mut Generator, mut value: V) -> R<()> {
        let mut class = self.object_class(&value)?;
        g.item = None;
        while let Some(step) = g.stack.pop() {
            match step {
                Step::FiberCall(mut call) => {
                    match self.unwind_fiber_call(&mut call,value.share()) {
                        Ok(()) => { g.stack.push(Step::FiberCall(call)); return Ok(()); }
                        Err(error) => {
                            let Some(raised) = self.thrown.take() else { return Err(error); };
                            value = raised;
                            class = self.object_class(&value)?;
                        }
                    }
                }
                Step::GeneratorCall(mut call) => {
                    match self.inject_generator_exception(&mut call, value.share()) {
                        Ok(()) => {
                            g.stack.push(Step::GeneratorCall(call));
                            return Ok(());
                        }
                        Err(error) => {
                            let Some(raised) = self.thrown.take() else { return Err(error) };
                            value = raised;
                            class = self.object_class(&value)?;
                        }
                    }
                }
                mut delegated @ (Step::Delegate(..) | Step::DelegatedExpression(..)) => {
                    let cursor = match &mut delegated {
                        Step::Delegate(cursor, _) | Step::DelegatedExpression(cursor, _) => cursor,
                        _ => unreachable!("delegation step"),
                    };
                    let action = match cursor {
                        Cursor::Object(_, _, _, _, CursorActivation::Generator(pending)) =>
                            Some(self.inject_generator_exception(pending, value.share())),
                        Cursor::Object(_, _, _, _, CursorActivation::Iterator(pending)) =>
                            Some(self.throw_into_iterator(pending, value.share())),
                        _ => None,
                    };
                    if let Some(action) = action {
                        match action {
                            Ok(()) => {
                                g.stack.push(delegated);
                                return Ok(());
                            }
                            Err(error) => {
                                let Some(raised) = self.thrown.take() else { return Err(error) };
                                value = raised;
                                class = self.object_class(&value)?;
                            }
                        }
                    }
                }
                Step::Catch(handlers) => {
                    for entry in handlers.chunks_exact(3) {
                        let clause = entry[1].body();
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
                            g.stack.push(Step::Block(entry[2].body_code(), 0));
                            return Ok(());
                        }
                    }
                }
                Step::Finally(body) => {
                    g.stack.push(Step::ReRaise(value));
                    g.stack.push(Step::Block(body,0));
                    return Ok(());
                }
                Step::ReRaise(previous) => {
                    self.chain_throwable(&value,&previous)?;
                }
                _ => {}
            }
        }
        self.thrown = Some(value);
        Err(format!("uncaught {class}"))
    }
    pub(super) fn resume(&mut self, g: &mut Generator, mut sent: Option<V>) -> R<()> {
        let previous = g.fiber_owner.and_then(|_| g.item.take());
        loop {
            match self.run_steps(g, sent.take()) {
                Err(e) => {
                    if let Some(exception) = self.thrown.take() {
                        self.gen_catch(g, exception)?
                    } else {
                        return Err(e);
                    }
                }
                other => {
                    if g.fiber_pause.is_some() {
                        g.item = previous;
                    }
                    return other;
                }
            }
        }
    }
    fn suspended_yield_value(&mut self, frame: &mut Frame, token: &T, expr: &Tokens) -> R<V> {
        if expr.is_empty() {
            return Ok(V::Null);
        }
        if !frame.ctx.returns_ref {
            return self.eval(frame,expr);
        }
        let previous = frame.capture_return_reference;
        frame.capture_return_reference = true;
        let result = self.reference_return(frame,token,expr);
        frame.capture_return_reference = previous;
        result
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
                Step::Finally(body) => g.stack.push(Step::Block(body,0)),
                Step::ReRaise(value) => {
                    self.thrown = Some(value);
                    return Err("pending generator exception".into());
                }
                Step::FinishReturn(value) => {
                    if self.finish_generator_return(g,value) {
                        return Ok(());
                    }
                }
                Step::FiberCall(mut call) => {
                    match self.run_fiber_call(&mut call,sent.take())? {
                        Some(output) => {
                            if self.deliver_fiber_result(g, call.target, output)? {
                                return Ok(());
                            }
                        }
                        None => {
                            let output = call.execution.item.take().map_or(V::Null, |pair| pair.1);
                            g.pause_in_fiber(output);
                            g.stack.push(Step::FiberCall(call));
                            return Ok(());
                        }
                    }
                }
                Step::GeneratorCall(mut call) => {
                    match self.continue_generator_call(&mut call, sent.take())? {
                        fiber_bridge::Progress::Returned(value) => {
                            if self.deliver_fiber_result(g, call.delivery, value)? {
                                return Ok(());
                            }
                        }
                        fiber_bridge::Progress::Suspended(value) => {
                            g.pause_in_fiber(value);
                            g.stack.push(Step::GeneratorCall(call));
                            return Ok(());
                        }
                    }
                }
                Step::FiberDelivery(delivery) => {
                    let input = sent.take().unwrap_or(V::Null);
                    if self.deliver_fiber_result(g, delivery, input)? {
                        return Ok(());
                    }
                }

                Step::Expression(resume) => {
                    let resumed = self.finish_suspended_expression(f, resume, sent.take().unwrap_or(V::Null))?;
                    if self.apply_resumed_expression(g, resumed)? { return Ok(()); }
                }
                Step::DelegatedExpression(mut cursor, resume) => {
                    match self.pull_generator_cursor(&mut cursor, sent.take(), g.fiber_owner)? {
                        fiber_bridge::Pull::Ready(Some(pair)) => {
                            g.stack.push(Step::DelegatedExpression(cursor, resume));
                            g.item = Some(pair);
                            g.count += 1;
                            return Ok(());
                        }
                        fiber_bridge::Pull::Suspended(value) => {
                            g.stack.push(Step::DelegatedExpression(cursor, resume));
                            g.fiber_pause = Some(value);
                            return Ok(());
                        }
                        fiber_bridge::Pull::Ready(None) => {}
                    }
                    let value = match cursor {
                        Cursor::Object(V::Object(id), ..) => self.generators.get(&id)
                            .and_then(|generator| generator.result.as_ref()).map_or(V::Null, V::share),
                        _ => V::Null,
                    };
                    let resumed = self.finish_suspended_expression(f, resume, value)?;
                    if self.apply_resumed_expression(g, resumed)? { return Ok(()); }
                }
                Step::Sent(dest) if s(&dest, 0) == "return" => {
                    if self.finish_generator_return(g,sent.take().unwrap_or(V::Null)) { return Ok(()); }
                }
                Step::Sent(dest) => {
                    if !dest.is_empty() {
                        self.assign(f, &dest, sent.take().unwrap_or(V::Null))?
                    }
                }
                Step::Delegate(mut cursor, dest) => {
                    match self.pull_generator_cursor(&mut cursor, sent.take(), g.fiber_owner)? {
                        fiber_bridge::Pull::Ready(Some(pair)) => {
                            g.stack.push(Step::Delegate(cursor, dest));
                            g.item = Some(pair);
                            g.count += 1;
                            return Ok(());
                        }
                        fiber_bridge::Pull::Suspended(value) => {
                            g.stack.push(Step::Delegate(cursor, dest));
                            g.fiber_pause = Some(value);
                            return Ok(());
                        }
                        fiber_bridge::Pull::Ready(None) => {}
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
                            if self.finish_generator_return(g,v) { return Ok(()); }
                            continue;
                        }
                        self.assign(f, &dest, v)?
                    }
                }
                Step::Each(mut cursor, dest, body, keyword) => {
                    if let Some(pair) = self.pull_foreach(f, &keyword, &mut cursor)? {
                        self.bind_iteration(f, &dest, pair)?;
                        g.stack.push(Step::Each(cursor, dest, body.clone(), keyword));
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
                                        || yes(&self.eval(f, at(a, i + 1)?.body())?)?);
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
                            let h = at(a, 1)?.body_code();
                            let (body, n) = statement_body(a, 2)?;
                            rest(n);
                            if s(a, 0) == "foreach" {
                                let j = seek(&h, "as")?;
                                g.stack.push(Step::Each(
                                    self.foreach_cursor(f, &h[..j], &h[j + 1..])?,
                                    h[j + 1..].into(),
                                    body,
                                    a[0].clone(),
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
                                Some(at(a, n - 1)?.body_code())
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
                            g.stack.push(Step::Block(at(a, 1)?.body_code(), 0));
                            continue;
                        }
                        _ => {}
                    }
                    let n = seek(a, ";")?;
                    let stmt = &a[..n];
                    rest(n + 1);
                    if g.fiber_trace_args.is_some() || g.fiber_owner.is_some() {
                        if let Some(token) = stmt.first() {
                            self.call_trace.location(f, token);
                        }
                        if let Some((value, next)) = self.fiber_suspend_statement(f, stmt)? {
                            g.stack.push(Step::FiberDelivery(next));
                            g.pause_in_fiber(value);
                            return Ok(());
                        }
                    }
                    if g.fiber_trace_args.is_some() || g.fiber_owner.is_some() {
                        if let Some(statements) = fibers::split_echo_outputs(stmt, &a[n]) {
                            g.stack.push(Step::Block(statements, 0));
                            continue;
                        }
                        if let Some(progress) = self.fiber_argument_call(f, stmt)? {
                            if self.continue_fiber_delivery(g, progress)? {
                                return Ok(());
                            }
                            continue;
                        }
                        if let Some(call) = self.prepare_generator_call(f, stmt)? {
                            g.stack.push(Step::GeneratorCall(Box::new(call)));
                            continue;
                        }
                        if let Some(call) = self.nested_fiber_call(f,stmt)? {
                            g.stack.push(Step::FiberCall(Box::new(call)));
                            continue;
                        }
                    }
                    if let Some((leaf, continuation)) = self.prepare_suspended_expression(f, stmt)? {
                        let resumed = self.evaluate_generator_leaf(f, &leaf, continuation)?;
                        if self.apply_resumed_expression(g, resumed)? { return Ok(()); }
                        continue;
                    }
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
                        let v = self.suspended_yield_value(f, &stmt[j], expr)?;
                        g.item = Some((k, v));
                        g.count += 1;
                        if !dest.is_empty() {
                            g.stack.push(Step::Sent(dest))
                        }
                        return Ok(());
                    }
                    match self.block(f, &a[..=n])? {
                        Flow::Next => {}
                        Flow::Return(v) => {
                            if self.finish_generator_return(g,v) { return Ok(()); }
                        },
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
        g.implicit_result = true;
        self.gen_return(g, V::Null)
    }

    fn evaluate_generator_leaf(
        &mut self, frame: &mut Frame, leaf: &Tokens, resume: generator_expressions::Resume,
    ) -> R<generator_expressions::Resumed> {
        use generator_expressions::Resumed;
        let body = &leaf[1..];
        if s(body, 0) == "from" {
            return Ok(Resumed::Delegate(self.eval(frame, &body[1..])?, resume));
        }
        let (key, expression) = if let Some(split) = generator_expressions::yield_arrow(leaf, 1) {
            (Some(self.eval(frame, &leaf[1..split])?), &leaf[split + 1..])
        } else {
            (None, body)
        };
        let value = self.suspended_yield_value(frame, &leaf[0], expression)?;
        Ok(Resumed::Yield(key, value, resume))
    }

    fn apply_resumed_expression(&mut self, generator: &mut Generator, resumed: generator_expressions::Resumed) -> R<bool> {
        use generator_expressions::Resumed;
        match resumed {
            Resumed::Leaf(leaf, continuation) => {
                let resumed = self.evaluate_generator_leaf(&mut generator.frame, &leaf, continuation)?;
                self.apply_resumed_expression(generator, resumed)
            }
            Resumed::Complete => Ok(false),
            Resumed::Return(value) => Ok(self.finish_generator_return(generator, value)),
            Resumed::Delegate(value, resume) => {
                generator.stack.push(Step::DelegatedExpression(self.cursor(value, true)?, resume));
                Ok(false)
            }
            Resumed::Yield(key, value, resume) => {
                let key = match key {
                    Some(key) => {
                        if let V::Int(index) = key { generator.index = generator.index.max(index); }
                        key
                    }
                    None => {
                        generator.index = generator.index.checked_add(1).ok_or("generator key overflow")?;
                        V::Int(generator.index)
                    }
                };
                generator.stack.push(Step::Expression(resume));
                generator.item = Some((key,value));
                generator.count += 1;
                Ok(true)
            }
        }
    }

    fn finish_generator_return(&mut self,generator:&mut Generator,value:V) -> bool {
        while let Some(step) = generator.stack.pop() {
            if let Step::Finally(body) = step {
                generator.stack.push(Step::FinishReturn(value));
                generator.stack.push(Step::Block(body,0));
                return false;
            }
        }
        generator.item = None;
        generator.result = Some(value);
        generator.frame = Frame::default();
        generator.trace_args = None;
        true
    }

    fn deliver_fiber_result(
        &mut self, generator: &mut Generator, target: fibers::Delivery, input: V,
    ) -> R<bool> {
        self.continue_fiber_delivery(generator, fiber_arguments::Progress::Returned(input, target))
    }

    fn continue_fiber_delivery(
        &mut self, generator: &mut Generator, mut progress: fiber_arguments::Progress,
    ) -> R<bool> {
        use fiber_arguments::Progress;
        let frame = &mut generator.frame;
        loop {
            let (input, target) = match progress {
                Progress::Returned(value, target) => (value, target),
                Progress::Suspended(value, target) => {
                    generator.stack.push(Step::FiberDelivery(target));
                    generator.pause_in_fiber(value);
                    return Ok(true);
                }
                Progress::User(call) => {
                    generator.stack.push(Step::FiberCall(call));
                    return Ok(false);
                }
                Progress::Generator(call) => {
                    generator.stack.push(Step::GeneratorCall(call));
                    return Ok(false);
                }
            };
            progress = match target {
                fibers::Delivery::Discard => return Ok(false),
                fibers::Delivery::Assign(place) => {
                    self.assign(frame, &place, input)?;
                    return Ok(false);
                }
                fibers::Delivery::Echo => {
                    self.emit_value(frame, input)?;
                    return Ok(false);
                }
                fibers::Delivery::Return => return Ok(self.finish_generator_return(generator, input)),
                fibers::Delivery::Invoke(name, line, next) => {
                    let argument = self.dynamic_return(input)?;
                    let value = self.named_at(frame, &name, vec![argument], line, false)?;
                    Progress::Returned(value, *next)
                }
                fibers::Delivery::Arguments(call, slot) => {
                    self.resume_fiber_arguments(frame, *call, slot, input)?
                }
                fibers::Delivery::Operation(op, left, next) => {
                    Progress::Returned(expr::binary(op, &left, &input)?, *next)
                }
            };
        }
    }

}
pub(super) fn statement_body(a: &Tokens, i: usize) -> R<(Code, usize)> {
    if s(a, i) == "{" {
        return Ok((a[i].body_code(), i + 1));
    }
    let n = i + seek(a.get(i..).ok_or("missing body")?, ";")?;
    Ok((a[i..=n].into(), n + 1))
}
