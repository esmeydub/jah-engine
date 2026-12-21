use super::mano_amiga::rank;
use super::*;
pub(super) fn binary(op: &str, left: &V, right: &V) -> R<V> {
    let operation = match op {
        "." => Op::Concat,
        "+" => Op::Add,
        "-" => Op::Sub,
        "*" => Op::Mul,
        "/" => Op::Div,
        "%" => Op::Mod,
        "<<" => Op::ShiftLeft,
        ">>" => Op::ShiftRight,
        "&" => Op::BitAnd,
        "|" => Op::BitOr,
        "==" => Op::LooseEq,
        "!=" => Op::LooseNe,
        "===" => Op::StrictEq,
        "!==" => Op::StrictNe,
        ">=" => Op::GreaterEq,
        "<=" => Op::LessEq,
        "<" => Op::Less,
        ">" => Op::Greater,
        _ => return Err(format!("operator {op}")),
    };
    super::super::binary(operation, left, right, OUTPUT_LIMIT)
        .map_err(|e| format!("operation {op} {e:?}"))
}
fn literal(raw: &str) -> R<V> {
    if raw.len() <= SOURCE_LIMIT && !raw.as_bytes().contains(&b'\\') {
        text(raw)
    } else {
        text(&decode(raw, false)?)
    }
}
fn global(n: &str) -> bool {
    matches!(
        n,
        "$GLOBALS"
            | "$_SERVER"
            | "$_POST"
            | "$_GET"
            | "$_REQUEST"
            | "$_COOKIE"
            | "$_FILES"
            | "$_ENV"
    )
}
#[derive(Clone, Copy, PartialEq)]
enum Access {
    Read,
    Isset,
    Coalesce,
}
enum Place {
    Var(String),
    Static(String, String),
    Property(ObjectId, String),
}
impl Request {
    fn hook(
        &mut self,
        o: ObjectId,
        k: &str,
        method: &'static str,
        value: Option<V>,
    ) -> R<Option<V>> {
        let name = self.objects.get(&o).ok_or("missing object")?.clone();
        let Some(fun) = self.method(&name, method) else {
            return Ok(None);
        };
        let guard = (o, k.to_string(), method);
        if !self.active_hooks.insert(guard.clone()) {
            return Ok(None);
        }
        let mut args = vec![text(k)?];
        if let Some(v) = value {
            args.push(v)
        }
        let result = self.call(fun, &name, Some(o), args);
        self.active_hooks.remove(&guard);
        result.map(Some)
    }
    fn accessor(&self, f: &Frame, o: ObjectId, k: &str, write: bool) -> R<Option<Rc<Accessor>>> {
        if f.ctx.property == k && matches!(f.vars.get("$this"),Some(V::Object(id)) if *id==o) {
            return Ok(None);
        }
        let mut name = self.objects.get(&o).ok_or("accessor class")?;
        while let Some(c) = self.classes.get(&name.to_ascii_lowercase()) {
            if c.hooks.is_empty() {
                name = &c.base;
                continue;
            }
            if let Some(a) = c.hooks.get(&(k.to_string(), write)) {
                return Ok(Some(a.clone()));
            }
            if c.hooks.contains_key(&(k.to_string(), !write)) && !c.fields.contains_key(k) {
                return Err("inaccessible virtual property".into());
            }
            name = &c.base;
        }
        Ok(None)
    }
    fn run_accessor(&mut self, o: ObjectId, a: &Accessor, value: Option<V>) -> R<V> {
        let mut frame = Frame {
            ctx: a.ctx.clone(),
            ..Default::default()
        };
        frame.ctx.called = self.objects.get(&o).ok_or("accessor class")?.clone();
        frame.vars.insert("$this".into(), V::Object(o));
        if let Some(v) = value {
            frame.vars.insert(a.parameter.clone(), v);
        }
        if a.body.is_generator() {
            return self.generator(frame, a.body.code.clone());
        }
        if a.short {
            return self.eval(&mut frame, &a.body.code);
        }
        match self.block(&mut frame, &a.body.code)? {
            Flow::Return(v) => Ok(v),
            Flow::Next => Ok(V::Null),
            _ => Err("hook flow".into()),
        }
    }
    fn property(&mut self, f: &Frame, o: ObjectId, k: &str, access: Access, last: bool) -> R<V> {
        self.initialize_ghost(o)?;
        let visible = self.visible(o, k, f);
        if visible {
            if let Some(a) = self.accessor(f, o, k, false)? {
                return self.run_accessor(o, &a, None);
            }
            if let Some(v) = self
                .heap
                .property(o, k.as_bytes())
                .map_err(|_| "property")?
            {
                if !matches!(v, V::Undefined) {
                    return Ok(v.share());
                }
            }
        }
        if access != Access::Read {
            let Some(exists) = self.hook(o, k, "__isset", None)? else {
                return Ok(V::Null);
            };
            if !yes(&exists)? {
                return Ok(V::Null);
            }
            if last && access == Access::Isset {
                return Ok(V::Bool(true));
            }
        }
        if let Some(v) = self.hook(o, k, "__get", None)? {
            return Ok(v);
        }
        if !visible {
            return Err(format!("inaccessible property {k}"));
        }
        Ok(V::Null)
    }
    fn write_field(&mut self, f: &Frame, o: ObjectId, k: &str, value: V) -> R<()> {
        self.initialize_ghost(o)?;
        let visible = self.visible(o, k, f);
        let class = self.object_class(&V::Object(o))?;
        if self.is_a(&class, "UnitEnum") {
            let op = if self
                .heap
                .property(o, k.as_bytes())
                .map_err(|_| "enum key")?
                .is_none()
            {
                "create dynamic"
            } else if matches!(value, V::Undefined) {
                "unset readonly"
            } else {
                "modify readonly"
            };
            return self.raise_error(format!("Cannot {op} property {class}::${}", k));
        }
        let remove = matches!(value, V::Undefined);
        if visible {
            if let Some(a) = self.accessor(f, o, k, true)? {
                if remove {
                    return Err("unset hooked property".into());
                }
                let value = self.run_accessor(o, &a, Some(value))?;
                if a.short {
                    self.heap
                        .set_property(o, &bytes(k)?, &value)
                        .map_err(|_| "hook write")?;
                }
                return Ok(());
            }
        }
        if !visible
            || self
                .heap
                .property(o, k.as_bytes())
                .map_err(|_| "property")?
                .is_none()
        {
            let handled = if remove {
                self.hook(o, k, "__unset", None)?
            } else {
                self.hook(o, k, "__set", Some(value.share()))?
            };
            if handled.is_some() {
                return Ok(());
            }
            if !visible {
                return Err(format!("inaccessible property {k}"));
            }
        }
        if remove {
            self.heap
                .unset_property(o, k.as_bytes())
                .map_err(|_| "property unset".into())
        } else {
            self.heap
                .set_property(o, &bytes(k)?, &value)
                .map_err(|_| "property write".into())
        }
    }
    fn read_variable(&self, f: &Frame, name: &str) -> R<V> {
        let vars = if global(name) { &self.globals } else { &f.vars };
        let Some(value) = vars.get(name) else {
            return Ok(V::Null);
        };
        Ok(self
            .heap
            .dereference(value)
            .map_err(|_| "variable reference")?
            .share())
    }
    fn read(&mut self, f: &Frame, p: &Place) -> R<V> {
        Ok(match p {
            Place::Var(k) => self.read_variable(f, k)?,
            Place::Property(o, k) => self.property(f, *o, k, Access::Read, true)?,
            Place::Static(c, k) => lookup(&self.classes.get(c).ok_or("static class")?.statics, k),
        })
    }
    fn static_owner(&mut self, f: &Frame, class: &str, key: &str, is_const: bool) -> R<String> {
        self.ensure(class)?;
        let mut id = class.to_ascii_lowercase();
        while let Some(decl) = self.classes.get(&id) {
            if (if is_const {
                &decl.constants
            } else {
                &decl.statics
            })
            .contains_key(key)
            {
                if !is_const {
                    let scope = &f.ctx.class;
                    match decl.visibility.get(key).map(String::as_str) {
                        Some("private") if !scope.eq_ignore_ascii_case(&id) => {
                            return Err("private static field".into())
                        }
                        Some("protected")
                            if scope.is_empty()
                                || !(self.is_a(scope, &id) || self.is_a(&id, scope)) =>
                        {
                            return Err("protected static field".into())
                        }
                        _ => {}
                    }
                }
                return Ok(id);
            }
            id = decl.base.to_ascii_lowercase()
        }
        Err(format!("unknown static {class}::{key}"))
    }
    fn target(&mut self, f: &mut Frame, t: &Tokens) -> R<V> {
        if s(t, 0).starts_with('$') || s(t, 0) == "(" {
            self.eval(f, t)
        } else {
            let name = spelling(t);
            if name.eq_ignore_ascii_case("parent") {
                return text(
                    &self
                        .classes
                        .get(&f.ctx.class.to_ascii_lowercase())
                        .ok_or("no parent")?
                        .base,
                );
            }
            text(&f.ctx.resolve(&name))
        }
    }
    fn field_name(&mut self, f: &mut Frame, x: &T) -> R<String> {
        if x.s() == "{" {
            string(&self.eval(f, x.body())?)
        } else if x.s().starts_with('$') {
            string(&lookup(&f.vars, x.s()))
        } else {
            Ok(x.s().into())
        }
    }
    fn var_name(&self, f: &Frame, name: &str) -> R<String> {
        if let Some(indirect) = name.strip_prefix("$$") {
            let v = string(&lookup(&f.vars, &format!("${}", indirect)))?;
            if matches!(v.as_str(), "this" | "GLOBALS") {
                return Err("protected variable".into());
            }
            return Ok(format!("${}", v));
        }
        Ok(name.into())
    }
    pub(super) fn assign(&mut self, f: &mut Frame, t: &Tokens, v: V) -> R<()> {
        if t.len() == 2 && s(t, 0) == "list" && s(t, 1) == "(" {
            let mut list = t[1].clone();
            list.as_list();
            return self.assign(f, &[list], v);
        }
        if t.len() == 1 && s(t, 0) == "[" {
            for (i, d) in t[0].body().split(|a| a.s() == ",").enumerate() {
                if !d.is_empty() {
                    let key = V::Int(i as i64);
                    let item = if matches!(v, V::Object(_))
                        && self.is_a(&self.object_class(&v)?, "ArrayAccess")
                    {
                        self.dispatch(f, &v, "offsetGet", vec![key])?
                    } else {
                        self.index(&v, &key)?
                    };
                    self.assign(f, d, item)?
                }
            }
            return Ok(());
        }
        let mut end = t.len();
        while end > 0 && s(t, end - 1) == "[" {
            end -= 1
        }
        let p = if end == 1 && s(t, 0).starts_with('$') {
            Place::Var(self.var_name(f, s(t, 0))?)
        } else if end >= 3 && s(t, end - 2) == "->" {
            let V::Object(id) = self.eval(f, &t[..end - 2])? else {
                return Err("property assignment".into());
            };
            Place::Property(id, self.field_name(f, &t[end - 1])?)
        } else if end >= 3 && s(t, end - 2) == "::" {
            let target = self.target(f, &t[..end - 2])?;
            let k = t[end - 1].s().strip_prefix('$').ok_or("static field")?;
            Place::Static(
                self.static_owner(f, &self.object_class(&target)?, k, false)?,
                k.into(),
            )
        } else {
            return Err(format!("unsupported assignment {}", spelling(t)));
        };
        let value = if end < t.len() {
            if t.len() - end > 32 {
                return Err("index depth".into());
            }
            let mut root = self.read(f, &p)?;
            if let V::Object(_) = root {
                for x in &t[end..t.len() - 1] {
                    if !matches!(root, V::Object(_))
                        || !self.is_a(&self.object_class(&root)?, "ArrayAccess")
                    {
                        return Err("indirect modification".into());
                    }
                    let offset = self.eval(f, x.body())?;
                    root = self.dispatch(f, &root, "offsetGet", vec![offset])?;
                }
                let end = t.len() - 1;
                if !matches!(root, V::Object(_))
                    || !self.is_a(&self.object_class(&root)?, "ArrayAccess")
                {
                    return Err("indirect offset write".into());
                }
                let offset = if t[end].body().is_empty() {
                    V::Null
                } else {
                    self.eval(f, t[end].body())?
                };
                if matches!(v, V::Undefined) {
                    self.dispatch(f, &root, "offsetUnset", vec![offset])?;
                } else {
                    self.dispatch(f, &root, "offsetSet", vec![offset, v])?;
                }
                return Ok(());
            }
            let mut keys = Vec::new();
            for (i, x) in t[end..].iter().enumerate() {
                if x.body().is_empty() && i + end == t.len() - 1 {
                    break;
                }
                keys.push(key(&self.eval(f, x.body())?)?);
            }
            if matches!(v, V::Undefined) {
                if keys.len() != t.len() - end {
                    return Err("missing unset key".into());
                }
                if let V::Array(a) = &mut root {
                    super::super::unset_path(a, &keys).map_err(|_| "unset path")?;
                }
            } else {
                let last = if keys.len() == t.len() - end {
                    keys.pop()
                } else {
                    None
                };
                if keys.is_empty() && !matches!(v, V::Reference(_)) {
                    if let (V::Array(arr), Some(k)) = (&root, &last) {
                        if let Some(V::Reference(id)) = arr.get(k) {
                            return self
                                .heap
                                .assign_reference(*id, &v)
                                .map_err(|_| "offset assignment".into());
                        }
                    }
                }
                super::super::set_array_value(&mut root, &keys, last, v, self.mode)
                    .map_err(|e| format!("array assignment {e:?}"))?;
            }
            root
        } else {
            v
        };
        match p {
            Place::Var(k) => {
                let dst = if global(&k) {
                    &mut self.globals
                } else {
                    &mut f.vars
                };
                if let Some(site) = f.locals.get(&k) {
                    self.locals.insert(site.clone(), value.share());
                }
                if !matches!(value, V::Undefined) {
                    if let Some(V::Reference(id)) = dst.get(&k) {
                        return self
                            .heap
                            .assign_reference(*id, &value)
                            .map_err(|_| "reference assignment".into());
                    }
                }
                dst.insert(k, value);
            }
            Place::Static(c, k) => {
                let class = self.classes.get_mut(&c).ok_or("field")?;
                if let Some(initial) = class.statics.get(&k) {
                    class.static_defaults.entry(k.clone()).or_insert_with(|| initial.share());
                }
                class.statics.insert(k, value);
            }
            Place::Property(o, k) => self.write_field(f, o, &k, value)?,
        }
        Ok(())
    }
    fn index(&self, v: &V, k: &V) -> R<V> {
        let k = key(k)?;
        match v {
            V::Null => Ok(V::Null),
            V::Array(a) => self
                .heap
                .dereference(a.get(&k).unwrap_or(&V::Null))
                .map(V::share)
                .map_err(|_| "offset reference".into()),
            V::Bytes(b) => {
                let n = k.as_int().ok_or("string index")?;
                let i = if n < 0 { b.len() as i64 + n } else { n };
                match b.as_bytes().get(i as usize) {
                    Some(c) => Ok(V::Bytes(
                        ByteString::from_bytes(&[*c], 1).map_err(|_| "offset")?,
                    )),
                    None => Ok(V::Null),
                }
            }
            _ => Err("not indexable".into()),
        }
    }
    fn bind_argument(&mut self, f: &mut Frame, t: &Tokens) -> R<V> {
        if t.len() == 1 && s(t, 0).starts_with('$') && s(t, 0) != "$this" {
            let k = self.var_name(f, s(t, 0))?;
            let vars = if global(&k) {
                &mut self.globals
            } else {
                &mut f.vars
            };
            let id = self
                .heap
                .reference_for(&lookup(vars, &k))
                .map_err(|_| "reference variable")?;
            vars.insert(k, V::Reference(id));
            return Ok(V::Reference(id));
        }
        if t.len() >= 3 && s(t, t.len() - 2) == "->" {
            let V::Object(id) = self.eval(f, &t[..t.len() - 2])? else {
                return Err("reference receiver".into());
            };
            let name = self.field_name(f, &t[t.len() - 1])?;
            let class = self.object_class(&V::Object(id))?;
            if self.is_a(&class, "UnitEnum") {
                return self.raise_error(format!(
                    "Cannot indirectly modify readonly property {class}::${}",
                    name
                ));
            }
            if !self.visible(id, &name, f) || self.accessor(f, id, &name, false)?.is_some() {
                return Err("property reference access".into());
            }
            return Ok(V::Reference(
                self.heap
                    .reference_property_at(id, &bytes(&name)?, None)
                    .map_err(|_| "property cell")?,
            ));
        }
        if t.len() > 1 && s(t, t.len() - 1) == "[" {
            let base = &t[..t.len() - 1];
            let mut a = match self.eval(f, base)? {
                V::Array(a) => a,
                V::Null => self.array(),
                obj @ V::Object(_) if self.is_a(&self.object_class(&obj)?, "ArrayAccess") => {
                    let key = self.eval(f, t[t.len() - 1].body())?;
                    let value = self.dispatch(f, &obj, "offsetGet", vec![key])?;
                    if !matches!(value, V::Object(_) | V::Reference(_)) {
                        return Err("non-addressable overloaded offset".into());
                    }
                    // A by-value offsetGet returning an object preserves its
                    // identity. Rebinding the local cell cannot replace the offset.
                    return Ok(V::Reference(
                        self.heap
                            .reference_for(&value)
                            .map_err(|_| "overloaded offset")?,
                    ));
                }
                _ => return Err("expected reference array".into()),
            };
            if t[t.len() - 1].body().is_empty() {
                let id = self
                    .heap
                    .reference_for(&V::Null)
                    .map_err(|_| "append reference")?;
                a.append(V::Reference(id))
                    .map_err(|_| "array append reference")?;
                self.assign(f, base, V::Array(a))?;
                return Ok(V::Reference(id));
            }
            let key = key(&self.eval(f, t[t.len() - 1].body())?)?;
            let id = self
                .heap
                .reference_for(a.get(&key).unwrap_or(&V::Null))
                .map_err(|_| "offset reference")?;
            a.set(key, V::Reference(id))
                .map_err(|_| "array reference")?;
            self.assign(f, base, V::Array(a))?;
            return Ok(V::Reference(id));
        }
        Err("reference argument must be addressable".into())
    }
    fn method_arguments(
        &mut self,
        f: &mut Frame,
        target: &V,
        name: &str,
        t: &Tokens,
        predicted: Option<&predictor::Target>,
    ) -> R<Vec<V>> {
        if t.is_empty() && matches!(target, V::Object(_) | V::Bytes(_)) {
            // Dispatch still resolves and validates the receiver.
            return Ok(Vec::new());
        }
        if !parts(t).any(|p| s(p, 1) == ":") {
            let fun = if let Some(target) = predicted {
                Some(target.fun.clone())
            } else {
                self.method(&self.object_class(target)?, name)
            };
            if let Some(fun) = fun {
                if fun.params.has_ampersand() {
                    let mut out = Vec::new();
                    for (i, expr) in parts(t).enumerate() {
                        if fun.params.slots().get(i).is_some_and(|p| p.ampersand) {
                            out.push(self.bind_argument(f, expr)?)
                        } else {
                            out.push(self.eval(f, expr)?)
                        }
                    }
                    return Ok(out);
                }
            }
            return self.arguments(f, t);
        }
        let class = self.object_class(target)?;
        self.ensure(&class)?;
        let func = self.method(&class, name).ok_or("unknown named call")?;
        let mut out = vec![];
        let mut named = false;
        for item in parts(t) {
            let (index, expr) = if s(item, 1) == ":" {
                named = true;
                let index = parts(&func.params)
                    .position(|param| {
                        param
                            .iter()
                            .any(|p| p.s().strip_prefix('$') == Some(s(item, 0)))
                    })
                    .ok_or("unknown argument name")?;
                (index, &item[2..])
            } else if named {
                return Err("positional argument after named".into());
            } else {
                (out.len(), item)
            };
            if index >= 256 {
                return Err("argument limit".into());
            }
            if index >= out.len() {
                out.resize_with(index + 1, || V::Undefined)
            }
            if !matches!(out[index], V::Undefined) {
                return Err("argument overwrite".into());
            }
            out[index] = self.eval(f, expr)?;
        }
        Ok(out)
    }
    fn arguments(&mut self, f: &mut Frame, t: &Tokens) -> R<Vec<V>> {
        let mut args = vec![];
        for arg in parts(t) {
            if s(arg, 0) == "..." {
                let a = self.eval(f, &arg[1..])?;
                for (_, v) in self.iterable_values(a)? {
                    args.push(v)
                }
            } else {
                args.push(self.eval(f, arg)?)
            }
            if args.len() > 16384 {
                return Err("argument limit".into());
            }
        }
        Ok(args)
    }
    fn interpolate(&mut self, f: &mut Frame, s: &str) -> R<V> {
        if !s
            .as_bytes()
            .windows(2)
            .any(|w| w[0] == b'$' && (w[1].is_ascii_alphabetic() || w[1] == b'_'))
        {
            return crate::compiler::units::double(s);
        }
        let b = s.as_bytes();
        let mut i = 0;
        let mut prev = 0;
        let mut out = String::new();
        while i < b.len() {
            if b[i] == b'\\' {
                i += 2;
                continue;
            }
            let brace = b[i..].starts_with(b"{$");
            if brace
                || b[i] == b'$'
                    && b.get(i + 1)
                        .is_some_and(|x| x.is_ascii_alphabetic() || *x == b'_')
            {
                out.push_str(&decode(&s[prev..i], true)?);
                if brace {
                    let end = i + s[i..].find('}').ok_or("interpolation")?;
                    let tokens = scan(format!("<?php {}", &s[i + 1..end]).as_bytes())?;
                    out.push_str(&string(&self.eval(f, &tokens)?)?);
                    i = end + 1;
                } else {
                    let start = i;
                    i += 1;
                    while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                        i += 1
                    }
                    out.push_str(&string(&self.read_variable(f, &s[start..i])?)?);
                }
                if out.len() > OUTPUT_LIMIT {
                    return Err("interpolation size".into());
                }
                prev = i;
            } else {
                i += 1
            }
        }
        out.push_str(&decode(&s[prev..], true)?);
        text(&out)
    }
    pub(super) fn eval(&mut self, f: &mut Frame, t: &Tokens) -> R<V> {
        self.access(f, t, Access::Read)
    }
    fn access(&mut self, f: &mut Frame, t: &Tokens, how: Access) -> R<V> {
        self.enter(t.len() + 1)?;
        let r = match t {
            [x] if x.s().starts_with('$') && !x.s().starts_with("$$") => {
                self.read_variable(f, x.s())
            }
            [x] if x.s().starts_with('\'') && x.binary().is_none() => literal(&x.s()[1..]),
            [x] if matches!(x.s().as_bytes(), [b'0'..=b'9']) => {
                Ok(V::Int(i64::from(x.s().as_bytes()[0] - b'0')))
            }
            [x] if x.s() == "(" => self.eval(f, x.body()),
            // Two simple operands have no precedence ambiguity. Evaluate
            // each normally so reads, references and work limits still apply.
            [lhs, op, rhs] if lhs.s().starts_with('$')
                && (rhs.s().starts_with('$') || matches!(rhs.s().as_bytes(), [b'0'..=b'9']))
                && matches!(op.s(), "+" | "-" | "*" | "/" | "%" | "<" | ">" | "<=" | ">=") => {
                self.eval(f, &t[..1]).and_then(|left| {
                    let right = self.eval(f, &t[2..])?;
                    binary(op.s(), &left, &right)
                })
            }
            _ => self.expression(f, t, how),
        };
        self.depth -= 1;
        r
    }
    fn expression(&mut self, f: &mut Frame, t: &Tokens, how: Access) -> R<V> {
        let first = at(t, 0)?.s();
        if first == "[" && matches!(s(t, 1), "fn" | "function" | "static") {
            return self.eval(f, &t[1..]);
        }
        if first == "clone" {
            let source = self.eval(f, &t[1..])?;
            let name = self.object_class(&source)?;
            let V::Object(id) = source else {
                return Err("non-object clone".into());
            };
            self.initialize_ghost(id)?;
            let clone = self.heap.shallow_clone(id).map_err(|_| "clone heap")?;
            if let Some(time) = self.dates.get(&id).copied() {
                self.dates.insert(clone, time);
            }
            self.objects.insert(clone, name.clone());
            if let Some(fun) = self.method(&name, "__clone") {
                self.call(fun, &name, Some(clone), vec![])?;
            }
            return Ok(V::Object(clone));
        }
        if first == "!"
            && seek(t, "instanceof").is_ok()
            && t.iter().skip(1).all(|x| rank(x.s()) >= 14)
        {
            return Ok(V::Bool(!yes(&self.eval(f, &t[1..])?)?));
        }
        if matches!(first, "++" | "--") && t[1..].iter().all(|x| rank(x.s()) == 99) {
            let v = self.eval(f, &t[1..])?;
            let next = binary(&first[..1], &v, &V::Int(1))?;
            self.assign(f, &t[1..], next.share())?;
            return Ok(next);
        }
        if let Some((last, place)) = t.split_last() {
            if matches!(last.s(), "++" | "--") && place.iter().all(|x| rank(x.s()) == 99) {
                let v = self.eval(f, place)?;
                self.assign(f, place, binary(&last.s()[..1], &v, &V::Int(1))?)?;
                return Ok(v);
            }
        }
        if matches!(
            first,
            "require" | "require_once" | "include" | "include_once"
        ) {
            let name = string(&self.eval(f, &t[1..])?)?;
            return self.load(f, &name, first.ends_with("_once"));
        }
        if first == "fn" || first == "static" && s(t, 1) == "fn" {
            let n = seek(t, "=>")?;
            let mut body = vec![T {
                spelling: "return".into(),
                pos: t[0].pos,
                plan: Default::default(),
            }];
            body.extend_from_slice(&t[n + 1..]);
            body.push(T {
                spelling: ";".into(),
                pos: t[0].pos,
                plan: Default::default(),
            });
            let mut captures = Vars::new();
            for (k, v) in &f.vars {
                if first != "static" || k != "$this" {
                    captures.insert(k.clone(), v.share());
                }
            }
            return self.closure(Rc::new(Function {
                ctx: f.ctx.clone(),
                captures,
                attributes: Code::default(),
                typed: seek(&t[..n], ":").is_ok(),
                params: t[seek(t, "(")?].body_code().into(),
                body: Body::new(body.into()),
                visibility: "public".into(),
            }));
        }
        if first == "function" || first == "static" && s(t, 1) == "function" {
            if let Ok(i) = seek(t, "use") {
                for capture in parts(at(t, i + 1)?.body()) {
                    if s(capture, 0) == "&" {
                        self.bind_argument(f, &capture[1..])?;
                    }
                }
            }
            let fun = self.function(f, t, true)?;
            return self.closure(fun);
        }
        if matches!(first, "!" | "@")
            && matches!(
                s(t, 1),
                "include" | "include_once" | "require" | "require_once"
            )
        {
            let v = self.eval(f, &t[1..])?;
            return if first == "!" {
                Ok(V::Bool(!yes(&v)?))
            } else {
                Ok(v)
            };
        }
        if let Some(i) = mano_amiga::operator(t) {
            let a = &t[..i];
            let b = &t[i + 1..];
            let op = s(t, i);
            if op == "xor" {
                let left = yes(&self.eval(f, a)?)?;
                let right = yes(&self.eval(f, b)?)?;
                return Ok(V::Bool(left ^ right));
            }
            if op == "=" && first == "!" {
                return Ok(V::Bool(!yes(&self.eval(f, &t[1..])?)?));
            }
            if op == "=" && a.last().is_some_and(|v| v.s() == "[") && s(b, 0) == "&" {
                let reference = self.bind_argument(f, &b[1..])?;
                let result = self
                    .heap
                    .dereference(&reference)
                    .map_err(|_| "reference")?
                    .share();
                self.assign(f, a, reference)?;
                return Ok(result);
            }
            if op == "="
                && a.len() == 1
                && first.starts_with('$')
                && first != "$this"
                && s(b, 0) == "&"
            {
                let reference = self.bind_argument(f, &b[1..])?;
                let result = self
                    .heap
                    .dereference(&reference)
                    .map_err(|_| "reference")?
                    .share();
                let vars = if global(first) {
                    &mut self.globals
                } else {
                    &mut f.vars
                };
                vars.insert(first.into(), reference);
                return Ok(result);
            }
            if op == "=" && a.len() >= 3 && s(a, a.len() - 2) == "->" {
                let V::Object(id) = self.eval(f, &a[..a.len() - 2])? else {
                    return Err("property assignment".into());
                };
                let key = self.field_name(f, &a[a.len() - 1])?;
                if b.len() == 2 && s(b, 0) == "&" && s(b, 1).starts_with('$') {
                    let n = self.var_name(f, s(b, 1))?;
                    if n == "$this"
                        || !self.visible(id, &key, f)
                        || self.accessor(f, id, &key, true)?.is_some()
                        || self.accessor(f, id, &key, false)?.is_some()
                    {
                        return Err("invalid property reference".into());
                    }
                    let vars = if global(&n) {
                        &mut self.globals
                    } else {
                        &mut f.vars
                    };
                    let src = lookup(vars, &n);
                    let cell = self
                        .heap
                        .reference_for(&src)
                        .map_err(|_| "reference limit")?;
                    self.heap
                        .bind_property(id, &bytes(&key)?, cell)
                        .map_err(|_| "property reference")?;
                    vars.insert(n, V::Reference(cell));
                    return Ok(self
                        .heap
                        .dereference(&V::Reference(cell))
                        .map_err(|_| "reference read")?
                        .share());
                }
                let value = self.eval(f, b)?;
                self.write_field(f, id, &key, value.share())?;
                return Ok(value);
            }
            if op == "=" {
                let v = self.eval(f, b)?;
                self.assign(f, a, v.share())?;
                return Ok(v);
            }
            let left = if matches!(op, "??" | "??=") {
                self.access(f, a, Access::Coalesce)?
            } else {
                self.eval(f, a)?
            };
            match op {
                "??" | "??=" if !matches!(left, V::Null) => return Ok(left),
                "??" => return self.eval(f, b),
                "?" => {
                    let colon = seek(b, ":")?;
                    return if yes(&left)? {
                        if colon == 0 {
                            Ok(left)
                        } else {
                            self.eval(f, &b[..colon])
                        }
                    } else {
                        self.eval(f, &b[colon + 1..])
                    };
                }
                "&&" | "and" => return Ok(V::Bool(yes(&left)? && yes(&self.eval(f, b)?)?)),
                "||" | "or" => return Ok(V::Bool(yes(&left)? || yes(&self.eval(f, b)?)?)),
                "instanceof" => {
                    let target = self.target(f, b)?;
                    return Ok(V::Bool(
                        matches!(left, V::Object(_))
                            && self.is_a(&self.object_class(&left)?, &string(&target)?),
                    ));
                }
                _ => {}
            }
            let mut right = self.eval(f, b)?;
            let mut left = left;
            if matches!(op, "." | ".=") {
                if matches!(left, V::Object(_)) {
                    left = self.dispatch(f, &left, "__toString", vec![])?;
                }
                if matches!(right, V::Object(_)) {
                    right = self.dispatch(f, &right, "__toString", vec![])?;
                }
            }
            if rank(op) == 1 {
                let v = if op == "??=" {
                    right
                } else {
                    binary(&op[..1], &left, &right)?
                };
                self.assign(f, a, v.share())?;
                return Ok(v);
            }
            return binary(op, &left, &right);
        }
        if matches!(
            first,
            "(object)"
                | "(float)"
                | "(double)"
                | "~"
                | "!"
                | "(bool)"
                | "(boolean)"
                | "(int)"
                | "(string)"
                | "@"
                | "-"
                | "(array)"
        ) {
            let v = if first == "@" {
                f.suppression += 1;
                let result = self.eval(f, &t[1..]);
                f.suppression -= 1;
                result?
            } else {
                self.eval(f, &t[1..])?
            };
            return match first {
                "(object)" => {
                    if matches!(v, V::Object(_)) {
                        return Ok(v);
                    }
                    let V::Object(id) = self.new_object("stdClass", vec![])? else {
                        return Err("object cast".into());
                    };
                    if matches!(v, V::Array(_)) {
                        for (k, v) in values(&v)? {
                            self.write_field(f, id, &string(&k)?, v)?;
                        }
                    } else if !matches!(v, V::Null) {
                        self.write_field(f, id, "scalar", v)?
                    }
                    Ok(V::Object(id))
                }
                "~" => {
                    if let V::Int(n) = v {
                        Ok(V::Int(!n))
                    } else {
                        Err("bitwise complement operand".into())
                    }
                }
                "!" => Ok(V::Bool(!yes(&v)?)),
                "(bool)" | "(boolean)" => Ok(V::Bool(yes(&v)?)),
                "(float)" | "(double)" => super::super::scalar_cast::apply(
                    super::super::CastKind::Float,
                    &v,
                    OUTPUT_LIMIT,
                    &mut self.work,
                )
                .map_err(|_| "float conversion".into()),
                "(int)" => Ok(V::Int(string(&v)?.parse().unwrap_or(0))),
                "(string)" if matches!(v, V::Object(_)) => {
                    let result = self.dispatch(f, &v, "__toString", vec![])?;
                    if !matches!(result, V::Bytes(_)) {
                        return Err("non-string conversion".into());
                    }
                    Ok(result)
                }
                "(string)" => text(&string(&v)?),
                "-" => binary("-", &V::Int(0), &v),
                "(array)" if !matches!(v, V::Array(_)) => {
                    if matches!(v, V::Null) {
                        self.list(&[])
                    } else {
                        self.list(&[v])
                    }
                }
                _ => Ok(v),
            };
        }
        let mut i = 1;
        let mut v = if first == "new" && s(t, 1) == "class" {
            let n = seek(t, "{")?;
            let mut decl = t[1..n].to_vec();
            if s(t, 2) == "(" {
                decl.remove(1);
            }
            let mut label = decl[0].clone();
            label.spelling =
                format!("class@anonymous\\0{}:{}", f.ctx.file.display(), t[1].pos).into();
            let name = qualify(&f.ctx.ns, label.s());
            decl.insert(1, label);
            if !self.known(&name) {
                self.declare(f, &decl, t[n].body())?
            }
            i = n + 1;
            // NEW allocates the receiver before evaluating constructor
            // arguments. Publish it only after argument evaluation succeeds.
            let obj = self.heap.object().map_err(|_| "object limit")?;
            let args = if s(t, 2) == "(" {
                self.arguments(f, t[2].body())?
            } else {
                vec![]
            };
            self.objects.insert(obj, name.clone());
            self.construct_instance(obj, &name, args)?
        } else if first == "match" && s(t, 1) == "(" && s(t, 2) == "{" {
            i = 3;
            let key = self.eval(f, t[1].body())?;
            let mut fallback = None;
            let mut selected = None;
            let mut matched = false;
            for part in parts(t[2].body()) {
                let end = seek(part, "=>").ok();
                let condition = &part[..end.unwrap_or(part.len())];
                if s(condition, 0) == "default" {
                    if fallback.is_some() {
                        return Err("duplicate default".into());
                    }
                    fallback = Some(&part[end.ok_or("default value")? + 1..]);
                    continue;
                }
                if !matched && selected.is_none() {
                    let candidate = self.eval(f, condition)?;
                    matched = yes(&binary("===", &key, &candidate)?)?;
                }
                if let Some(n) = end {
                    if matched {
                        selected = Some(&part[n + 1..])
                    }
                    matched = false;
                }
            }
            self.eval(f, selected.or(fallback).ok_or("unhandled match")?)?
        } else if first == "(" {
            self.eval(f, t[0].body())?
        } else if first == "[" || first == "array" && s(t, 1) == "(" {
            if first == "array" {
                i = 2
            }
            let mut a = self.array();
            for p in parts(t[i - 1].body()) {
                if s(p, 0) == "..." {
                    let src = self.eval(f, &p[1..])?;
                    for (k, v) in self.iterable_values(src)? {
                        match k {
                            _ if key(&k)?.as_int().is_some() => {
                                a.append(v).map_err(|_| "array spread")?;
                            }
                            _ => {
                                a.set(key(&k)?, v).map_err(|_| "array spread")?;
                            }
                        }
                    }
                    continue;
                }
                if let Some(j) = p
                    .iter()
                    .position(|x| x.s() == "=>")
                    .filter(|&j| !p[..j].iter().any(|x| x.s() == "fn"))
                {
                    let k = key(&self.eval(f, &p[..j])?)?;
                    let v = if s(p, j + 1) == "&" {
                        self.bind_argument(f, &p[j + 2..])?
                    } else {
                        self.eval(f, &p[j + 1..])?
                    };
                    a.set(k, v).map_err(|_| "array field")?;
                } else {
                    let val = if s(p, 0) == "&" {
                        self.bind_argument(f, &p[1..])?
                    } else {
                        self.eval(f, p)?
                    };
                    a.append(val).map_err(|_| "array item")?;
                }
            }
            V::Array(a)
        } else if let Some(raw) = t[0].binary() {
            V::Bytes(ByteString::from_bytes(raw, OUTPUT_LIMIT).map_err(|_| "literal size")?)
        } else if let Some(raw) = first.strip_prefix('§') {
            text(raw)?
        } else if let Some(raw) = first.strip_prefix('\'') {
            literal(raw)?
        } else if let Some(raw) = first.strip_prefix('"') {
            self.interpolate(f, raw)?
        } else if first.starts_with('$') {
            if first.starts_with("$$") {
                self.read_variable(f, &self.var_name(f, first)?)?
            } else {
                self.read_variable(f, first)?
            }
        } else if first.starts_with("0b") || first.starts_with("0B") {
            V::Int(i64::from_str_radix(&first[2..], 2).map_err(|_| "binary literal")?)
        } else if first.starts_with("0o") || first.starts_with("0O") {
            V::Int(i64::from_str_radix(&first[2..], 8).map_err(|_| "octal literal")?)
        } else if first.starts_with("0x") || first.starts_with("0X") {
            V::Int(i64::from_str_radix(&first[2..], 16).map_err(|_| "hexadecimal literal")?)
        } else if let Ok(n) = first.parse::<i64>() {
            V::Int(if first.starts_with("0") && first.len() > 1 {
                i64::from_str_radix(first, 8).map_err(|_| "octal literal")?
            } else {
                n
            })
        } else if first
            .as_bytes()
            .first()
            .is_some_and(|b| b.is_ascii_digit() || *b == b'.')
            && first.contains(['.', 'e', 'E'])
        {
            V::Float(first.parse().map_err(|_| "floating point literal")?)
        } else {
            let make = first == "new";
            let start = usize::from(make);
            i = start + 1;
            if s(t, start) == "\\" {
                i += 1
            }
            while s(t, i) == "\\" {
                i += 2
            }
            let names = t.get(start..i).ok_or("qualified name")?;
            let joined;
            let name = if let [x] = names {
                x.s()
            } else {
                joined = spelling(names);
                joined.as_str()
            };
            let short = name.trim_start_matches('\\');
            if make {
                let class = if s(t, i) == "->" && s(t, start).starts_with('$') {
                    while s(t, i) == "->" {
                        i += 2;
                        while s(t, i) == "[" {
                            i += 1;
                        }
                    }
                    self.eval(f, t.get(start..i).ok_or("missing class property")?)?
                } else if s(t, i) == "[" {
                    while s(t, i) == "[" {
                        i += 1;
                    }
                    self.eval(f, &t[start..i])?
                } else if s(t, i) == "::" && s(t, i + 1).starts_with('$') {
                    i += 2;
                    self.eval(f, &t[start..i])?
                } else {
                    self.target(f, names)?
                };
                let args = if s(t, i) == "(" {
                    i += 1;
                    self.arguments(f, t[i - 1].body())?
                } else {
                    vec![]
                };
                self.new_object(&self.object_class(&class)?, args)?
            } else if s(t, i) == "::" {
                self.target(f, names)?
            } else if s(t, i) == "(" {
                let arg = t[i].body();
                i += 1;
                match short {
                    "array_walk" if s(arg, 0) != "..." => {
                        let fields: Vec<_> = parts(arg).collect();
                        if !(2..=3).contains(&fields.len()) {
                            return Err("array_walk arguments".into());
                        }
                        let input = self.eval(f, fields[0])?;
                        let callback = self.eval(f, fields[1])?;
                        let extra = fields.get(2).map(|t| self.eval(f, t)).transpose()?;
                        let by_ref = match &callback {
                            V::Object(id) => self.closures.get(id).is_some_and(|fun| {
                                fun.params.slots().first().is_some_and(|p| p.ampersand)
                            }),
                            _ => false,
                        };
                        let mut output = self.array();
                        for (key_v, item) in values(&input)? {
                            let cell = if by_ref {
                                Some(
                                    self.heap
                                        .reference_for(&item)
                                        .map_err(|_| "walk reference")?,
                                )
                            } else {
                                None
                            };
                            let mut args = vec![cell.map_or(item, V::Reference), key_v.share()];
                            if let Some(v) = &extra {
                                args.push(v.share())
                            }
                            self.invoke(&callback, args)?;
                            if let Some(id) = cell {
                                let value = self
                                    .heap
                                    .dereference(&V::Reference(id))
                                    .map_err(|_| "walk value")?
                                    .share();
                                output.set(key(&key_v)?, value).map_err(|_| "walk array")?;
                            }
                        }
                        if by_ref {
                            self.assign(f, fields[0], V::Array(output))?
                        }
                        V::Bool(true)
                    }
                    "extract" if s(arg, 0) != "..." => {
                        let args = self.arguments(f, arg)?;
                        if args.len() > 2 || !matches!(args.get(1), None | Some(V::Int(0 | 1))) {
                            return Err("unsupported extract flags".into());
                        }
                        let mut count = 0;
                        for (key, v) in values(args.first().ok_or("missing extract array")?)? {
                            let name = string(&key)?;
                            if name.is_empty()
                                || name == "this"
                                || name == "GLOBALS"
                                || name.as_bytes()[0].is_ascii_digit()
                                || !name
                                    .bytes()
                                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b >= 128)
                            {
                                continue;
                            }
                            let k = format!("${}", name);
                            let vars = if global(&k) {
                                &mut self.globals
                            } else {
                                &mut f.vars
                            };
                            if matches!(args.get(1), Some(V::Int(1))) && vars.contains_key(&k) {
                                continue;
                            }
                            vars.insert(k, v);
                            count += 1;
                        }
                        V::Int(count)
                    }
                    _ if arg.len() == 1 && s(arg, 0) == "..." => {
                        let id = short.to_ascii_lowercase();
                        let resolved = f
                            .ctx
                            .imported_functions
                            .get(short)
                            .cloned()
                            .unwrap_or_else(|| qualify(&f.ctx.ns, short))
                            .to_ascii_lowercase();
                        if let Some(fun) = self
                            .functions
                            .get(&resolved)
                            .or_else(|| self.functions.get(&id))
                        {
                            self.closure(fun.clone())?
                        } else {
                            if !yes(&self.named(
                                &Frame::default(),
                                "function_exists",
                                vec![text(short)?],
                            )?)? {
                                return Err(format!("unknown callable {short}"));
                            }
                            let id = self.heap.object().map_err(|_| "closure limit")?;
                            self.objects.insert(id, "Closure".into());
                            self.named_callbacks
                                .insert(id, (f.ctx.clone(), short.into()));
                            V::Object(id)
                        }
                    }
                    "end" | "reset" | "array_shift" | "array_pop" | "array_unshift"
                    | "array_splice" => {
                        let target = parts(arg).next().ok_or("array argument")?;
                        if !s(target, 0).starts_with('$')
                            || (target.len() != 1
                                && !(target.len() == 3
                                    && s(target, 1) == "->"
                                    && !s(target, 2).starts_with('$')))
                        {
                            return Err("mutable array variable required".into());
                        }
                        let args = self.arguments(f, arg)?;
                        let op = super::super::Sequence::named(short.as_bytes())
                            .ok_or("array operation")?;
                        if !op.accepts(args.len()) {
                            return Err("array argument count".into());
                        }
                        let (value, array) = super::super::sequence::apply(
                            op,
                            &args,
                            self.mode,
                            OUTPUT_LIMIT,
                            &mut self.work,
                            &self.heap,
                        )
                        .map_err(|e| format!("{short} {e:?}"))?;
                        self.assign(f, target, array.ok_or("array update")?)?;
                        value
                    }
                    "sscanf" => {
                        let p: Vec<_> = parts(arg).collect();
                        if p.len() != 3 {
                            return Err("single scanf output supported".into());
                        }
                        let input = string(&self.eval(f, p[0])?)?;
                        let format = string(&self.eval(f, p[1])?)?;
                        let prefix = format.strip_suffix("%s").ok_or("scanf format")?;
                        if prefix.contains('%') || prefix.contains(char::is_whitespace) {
                            return Err("scanf prefix".into());
                        }
                        if let Some(word) = input
                            .strip_prefix(prefix)
                            .and_then(|s| s.split_ascii_whitespace().next())
                        {
                            self.assign(f, p[2], text(word)?)?;
                            V::Int(1)
                        } else if prefix.starts_with(&input)
                            || input
                                .strip_prefix(prefix)
                                .is_some_and(|v| v.trim().is_empty())
                        {
                            V::Int(-1)
                        } else {
                            V::Int(0)
                        }
                    }
                    "parse_str" => {
                        let parts: Vec<_> = parts(arg).collect();
                        if parts.len() != 2 {
                            return Err("query arguments".into());
                        }
                        let input = string(&self.eval(f, parts[0])?)?;
                        let mut data = self.array();
                        if input.split('&').count() > 1000 {
                            return Err("query variable limit".into());
                        }
                        for entry in input.split('&').filter(|p| !p.is_empty()) {
                            let (key, value) = entry.split_once('=').unwrap_or((entry, ""));
                            let name = string(&self.named(f, "urldecode", vec![text(key)?])?)?
                                .trim_start_matches(' ')
                                .replace([' ', '.'], "_");
                            if name.contains('[') {
                                return Err("nested query field".into());
                            }
                            if name.is_empty() {
                                continue;
                            }
                            let v = self.named(f, "urldecode", vec![text(value)?])?;
                            data.set(Key::bytes(name.as_bytes()), v)
                                .map_err(|_| "query count")?;
                        }
                        self.assign(f, parts[1], V::Array(data))?;
                        V::Null
                    }
                    "preg_match" if parts(arg).count() == 3 => {
                        let args: Vec<_> = parts(arg).collect();
                        let pattern = string(&self.eval(f, args[0])?)?;
                        let subject = string(&self.eval(f, args[1])?)?;
                        let mut names = Map::new();
                        let m = if pattern.contains("(?<") || pattern.contains("(?P<") {
                            pattern::groups::search(
                                &pattern,
                                &subject,
                                &mut self.work,
                                None,
                                None,
                                &mut 0,
                                &mut names,
                            )?
                        } else {
                            self.first_match(&pattern, &subject)?
                        };
                        let mut fields = self.array();
                        for (i, v) in m.iter().enumerate() {
                            if let Some(key) = names.get(&i) {
                                fields
                                    .set(Key::bytes(key.as_bytes()), v.share())
                                    .map_err(|_| "named capture")?;
                            }
                            fields.append(v.share()).map_err(|_| "capture")?;
                        }
                        let matches = V::Array(fields);
                        self.assign(f, args[2], matches)?;
                        V::Int(i64::from(!m.is_empty()))
                    }
                    "preg_match_all" => {
                        let p: Vec<_> = parts(arg).collect();
                        if !(3..=4).contains(&p.len())
                            || p[2].len() != 1
                            || !s(p[2], 0).starts_with('$')
                        {
                            return Err("capture arguments".into());
                        }
                        let pattern = string(&self.eval(f, p[0])?)?;
                        let subject = string(&self.eval(f, p[1])?)?;
                        if p.len() == 3 {
                            let Ok(group) = self.matches_all(&pattern, &subject) else {
                                let mut hits = vec![];
                                let mut columns = 0;
                                pattern::groups::search(
                                    &pattern,
                                    &subject,
                                    &mut self.work,
                                    None,
                                    Some(&mut hits),
                                    &mut columns,
                                    &mut Map::new(),
                                )?;
                                let mut out = self.array();
                                for col in 0..columns {
                                    let mut list = self.array();
                                    for (_, _, row, _) in &hits {
                                        list.append(row.get(col).map_or(text("")?, V::share))
                                            .map_err(|_| "capture limit")?;
                                    }
                                    out.append(V::Array(list)).map_err(|_| "columns")?;
                                }
                                self.assign(f, p[2], V::Array(out))?;
                                return Ok(V::Int(hits.len() as i64));
                            };
                            let V::Array(ref data) = group else {
                                return Err("match list".into());
                            };
                            let count = data.len();
                            self.assign(f, p[2], self.list(&[group])?)?;
                            return Ok(V::Int(count as i64));
                        }
                        let flags = self.eval(f, p[3])?;
                        if !matches!(flags,V::Int(n) if n & 2 != 0)
                            || !pattern::excludes(&pattern, &subject)
                        {
                            if !matches!(flags, V::Int(2 | 258)) {
                                return Err("pattern flags".into());
                            }
                            let mut hits = vec![];
                            let mut names = Map::new();
                            pattern::groups::search(
                                &pattern,
                                &subject,
                                &mut self.work,
                                None,
                                Some(&mut hits),
                                &mut 0,
                                &mut names,
                            )?;
                            let mut out = self.array();
                            for (_, _, row, offsets) in &hits {
                                let mut values = self.array();
                                for (index, (v, n)) in row.iter().zip(offsets).enumerate() {
                                    let item = if matches!(flags, V::Int(258)) {
                                        self.list(&[v.share(), V::Int(*n)])?
                                    } else {
                                        v.share()
                                    };
                                    if let Some(name) = names.get(&index) {
                                        values
                                            .set(Key::bytes(name.as_bytes()), item.share())
                                            .map_err(|_| "named capture")?;
                                    }
                                    values.append(item).map_err(|_| "offsets")?;
                                }
                                out.append(V::Array(values)).map_err(|_| "rows")?;
                            }
                            self.assign(f, p[2], V::Array(out))?;
                            return Ok(V::Int(hits.len() as i64));
                        }
                        self.assign(f, p[2], V::Array(self.array()))?;
                        V::Int(0)
                    }
                    "ksort" | "krsort" if (1..=2).contains(&parts(arg).count()) => {
                        let target = parts(arg).next().ok_or("sort array")?;
                        let mut v = values(&self.eval(f, target)?)?;
                        let flags = if let Some(mode) = parts(arg).nth(1) {
                            self.eval(f, mode)?
                        } else {
                            V::Int(0)
                        };
                        if matches!(flags, V::Int(6)) {
                            let mut items = v
                                .into_iter()
                                .map(|row| Ok((string(&row.0)?, row)))
                                .collect::<R<Vec<_>>>()?;
                            items.sort_by(|a, b| natural_order(a.0.as_bytes(), b.0.as_bytes()));
                            v = items.into_iter().map(|(_, row)| row).collect()
                        } else if matches!(flags, V::Int(0))
                            && v.iter().all(|(k, _)| matches!(k, V::Int(_)))
                        {
                            v.sort_by_key(|(k, _)| if let V::Int(n) = k { *n } else { 0 });
                        } else {
                            return Err("sort key domain".into());
                        }
                        if short == "krsort" {
                            v.reverse()
                        }
                        let mut new = self.array();
                        for (k, value) in v {
                            new.set(key(&k)?, value).map_err(|_| "ksort")?;
                        }
                        self.assign(f, target, V::Array(new))?;
                        V::Bool(true)
                    }
                    "isset" => {
                        let mut ok = true;
                        for p in parts(arg) {
                            if matches!(self.access(f, p, Access::Isset)?, V::Null | V::Undefined) {
                                ok = false;
                                break;
                            }
                        }
                        V::Bool(ok)
                    }
                    "empty" => V::Bool(!yes(&self.access(f, arg, Access::Coalesce)?)?),
                    _ => {
                        let key = qualify(&f.ctx.ns, short).to_ascii_lowercase();
                        let fun = self
                            .functions
                            .get(&key)
                            .or_else(|| self.functions.get(&short.to_ascii_lowercase()))
                            .cloned();
                        let args = if let Some(fun) = fun.filter(|x| x.params.has_ampersand()) {
                            let mut inputs = vec![];
                            for (i, item) in parts(arg).enumerate() {
                                let ref_param =
                                    fun.params.slots().get(i).is_some_and(|p| p.by_reference);
                                inputs.push(if ref_param {
                                    self.bind_argument(f, item)?
                                } else {
                                    self.eval(f, item)?
                                })
                            }
                            inputs
                        } else {
                            self.arguments(f, arg)?
                        };
                        self.named(f, short, args)?
                    }
                }
            } else {
                match short {
                    "EXTR_SKIP" => V::Int(1),
                    "EXTR_OVERWRITE" => V::Int(0),
                    "PHP_OS" | "PHP_OS_FAMILY" if cfg!(target_os = "linux") => text("Linux")?,
                    "GLOB_ONLYDIR" => V::Int(8192),
                    "ENT_QUOTES" => V::Int(3),
                    "ENT_SUBSTITUTE" => V::Int(8),
                    "T_CLASS" => V::Int(336),
                    "T_NS_SEPARATOR" => V::Int(402),
                    "T_STRING" => V::Int(262),
                    "T_WHITESPACE" => V::Int(396),
                    "T_NAMESPACE" => V::Int(342),
                    "T_NAME_QUALIFIED" => V::Int(265),
                    "PREG_OFFSET_CAPTURE" => V::Int(256),
                    "PREG_SPLIT_DELIM_CAPTURE" => V::Int(2),
                    "PREG_SET_ORDER" => V::Int(2),
                    "LOG_USER" => V::Int(8),
                    "PHP_URL_HOST" => V::Int(1),
                    "PHP_URL_SCHEME" => V::Int(0),
                    "PHP_URL_PATH" => V::Int(5),
                    "PHP_URL_QUERY" => V::Int(6),
                    "PHP_URL_FRAGMENT" => V::Int(7),
                    "PHP_URL_PORT" => V::Int(2),
                    "PHP_URL_USER" => V::Int(3),
                    "PHP_URL_PASS" => V::Int(4),
                    "SORT_NATURAL" => V::Int(6),
                    "FILTER_VALIDATE_INT" => V::Int(257),
                    "FILTER_VALIDATE_FLOAT" => V::Int(259),
                    "FILTER_REQUIRE_SCALAR" => V::Int(33554432),
                    "FILTER_REQUIRE_ARRAY" => V::Int(16777216),
                    "FILTER_FORCE_ARRAY" => V::Int(67108864),
                    "FILTER_CALLBACK" => V::Int(1024),
                    "FILTER_NULL_ON_FAILURE" => V::Int(134217728),
                    "FILTER_FLAG_NO_PRIV_RANGE" => V::Int(8388608),
                    "FILTER_FLAG_NO_RES_RANGE" => V::Int(4194304),
                    "FILTER_UNSAFE_RAW" | "FILTER_DEFAULT" => V::Int(516),
                    "FILTER_VALIDATE_BOOLEAN" | "FILTER_VALIDATE_BOOL" => V::Int(258),
                    "FILTER_VALIDATE_URL" => V::Int(273),
                    "PATHINFO_EXTENSION" => V::Int(4),
                    "FILTER_VALIDATE_IP" => V::Int(275),
                    "FILTER_FLAG_IPV6" => V::Int(2097152),
                    "__PROPERTY__" => text(&f.ctx.property)?,
                    "__METHOD__" => text(&f.ctx.method)?,
                    "__FUNCTION__" => text(&f.ctx.function)?,
                    "__CLASS__" => text(&f.ctx.class)?,
                    "__NAMESPACE__" => text(&f.ctx.ns)?,
                    "__FILE__" => text(f.ctx.file.to_str().ok_or("filename")?)?,
                    "__DIR__" => text(
                        f.ctx
                            .file
                            .parent()
                            .and_then(Path::to_str)
                            .ok_or("directory")?,
                    )?,
                    _ if self.declared.contains_key(&qualify(&f.ctx.ns, &name)) => {
                        lookup(&self.declared, &qualify(&f.ctx.ns, &name))
                    }
                    _ if self.declared.contains_key(short) => lookup(&self.declared, short),
                    _ => self
                        .constants
                        .lookup(short.as_bytes(), DEFAULT_LIMITS)
                        .map_err(|_| "constant lookup")?
                        .ok_or_else(|| format!("unknown constant {short}"))?,
                }
            }
        };
        while i < t.len() {
            if how != Access::Read && matches!(v, V::Null | V::Undefined) {
                return Ok(V::Null);
            }
            match t[i].s() {
                "[" => {
                    let k = if t[i].body().is_empty() && matches!(v, V::Object(_)) {
                        V::Null
                    } else {
                        self.eval(f, t[i].body())?
                    };
                    if matches!(v, V::Object(_))
                        && self.is_a(&self.object_class(&v)?, "ArrayAccess")
                    {
                        if how != Access::Read {
                            if !yes(&self.dispatch(f, &v, "offsetExists", vec![k.share()])?)? {
                                return Ok(V::Null);
                            }
                            if how == Access::Isset && i + 1 == t.len() {
                                return Ok(V::Bool(true));
                            }
                        }
                        v = self.dispatch(f, &v, "offsetGet", vec![k])?;
                    } else {
                        if how != Access::Read && matches!(v, V::Bool(_) | V::Int(_) | V::Float(_))
                        {
                            return Ok(V::Null);
                        }
                        v = self.index(&v, &k)?;
                    }
                    i += 1;
                }
                "(" => {
                    if t[i].body().len() == 1 && s(t[i].body(), 0) == "..." {
                        v = self.dispatch(f, &text("Closure")?, "fromCallable", vec![v])?;
                        i += 1;
                        continue;
                    }
                    let args = self.arguments(f, t[i].body())?;
                    v = self.invoke(&v, args)?;
                    i += 1;
                }
                "->" | "?->" | "::" => {
                    let stat = t[i].s() == "::";
                    if t[i].s() == "?->" && matches!(v, V::Null) {
                        return Ok(V::Null);
                    }
                    let x = at(t, i + 1)?;
                    i += 2;
                    let dynamic;
                    let name = if (stat && s(t, i) != "(")
                        || (x.s() != "{" && !x.s().starts_with('$'))
                    {
                        x.s()
                    } else {
                        dynamic = self.field_name(f, x)?;
                        &dynamic
                    };
                    if s(t, i) == "(" && t[i].body().len() == 1 && s(t[i].body(), 0) == "..." {
                        let pair = self.list(&[v, text(name)?])?;
                        v = self.dispatch(f, &text("Closure")?, "fromCallable", vec![pair])?;
                        i += 1;
                    } else if s(t, i) == "(" {
                        // Match against the evaluated receiver, not its variable:
                        // argument evaluation may reassign that variable or recurse.
                        let site = self.predict.then_some(x.pos);
                        let predicted = match (site, &v) {
                            (Some(pos), V::Object(o)) => self
                                .objects
                                .get(o)
                                .and_then(|class| self.methods.probe(pos, class, name)),
                            _ => None,
                        };
                        let args =
                            self.method_arguments(f, &v, name, t[i].body(), predicted.as_deref())?;
                        i += 1;
                        let forward = stat && matches!(first, "self" | "parent" | "static");
                        v = self.dispatch_scope(f, &v, name, args, forward, site, predicted)?;
                    } else if stat {
                        let c = self.object_class(&v)?;
                        v = if let Some(n) = self.spl_constant(&c, name) {
                            V::Int(n)
                        } else if c.eq_ignore_ascii_case("ReflectionAttribute")
                            && name == "IS_INSTANCEOF"
                        {
                            V::Int(2)
                        } else if name == "class" {
                            text(&c)?
                        } else if let Some(k) = name.strip_prefix('$') {
                            let id = self.static_owner(f, &c, k, false)?;
                            self.read(f, &Place::Static(id, k.into()))?
                        } else if c.eq_ignore_ascii_case(&f.ctx.class)
                            && f.declared_constants.contains_key(name)
                        {
                            lookup(&f.declared_constants, name)
                        } else {
                            let id = self.static_owner(f, &c, name, true)?;
                            lookup(&self.classes[&id].constants, name)
                        };
                    } else if let V::Object(obj) = v {
                        v = self.property(f, obj, name, how, i == t.len())?
                    } else {
                        return Err(format!("property {name} on {}", v.kind()));
                    }
                }
                _ => return Err(format!("unexpected token {} after {first}", t[i].s())),
            }
        }
        Ok(v)
    }
}

fn natural_order(mut a: &[u8], mut b: &[u8]) -> std::cmp::Ordering {
    loop {
        a = a.trim_ascii_start();
        b = b.trim_ascii_start();
        let (Some(&x), Some(&y)) = (a.first(), b.first()) else {
            return a.len().cmp(&b.len());
        };
        if x.is_ascii_digit() && y.is_ascii_digit() {
            let m = a.iter().take_while(|v| v.is_ascii_digit()).count();
            let n = b.iter().take_while(|v| v.is_ascii_digit()).count();
            let ord = if x == b'0' || y == b'0' {
                a[..m].cmp(&b[..n])
            } else {
                m.cmp(&n).then_with(|| a[..m].cmp(&b[..n]))
            };
            if !ord.is_eq() {
                return ord;
            }
            a = &a[m..];
            b = &b[n..];
        } else if x != y {
            return x.cmp(&y);
        } else {
            a = &a[1..];
            b = &b[1..]
        }
    }
}
