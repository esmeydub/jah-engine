use super::*;
impl Request {
    fn accessors(decl: &mut Class, ctx: &Context, name: &str, mut code: &Tokens) -> R<bool> {
        let mut backed = false;
        if code.is_empty() {
            return Err("missing hooks".into());
        }
        while !code.is_empty() {
            let setter = match s(code, 0) {
                "set" => true,
                "get" => false,
                _ => return Err("unsupported property hook".into()),
            };
            code = &code[1..];
            let mut parameter = "$value".to_owned();
            if setter && s(code, 0) == "(" {
                parameter = code[0]
                    .body()
                    .iter()
                    .map(T::s)
                    .find(|n| n.starts_with('$'))
                    .ok_or("hook parameter")?
                    .to_owned();
                code = &code[1..];
            }
            let short = s(code, 0) == "=>";
            let body = if short {
                let end = seek(code, ";")?;
                let body: Code = Rc::from(&code[1..end]);
                code = &code[end + 1..];
                body
            } else if s(code, 0) == "{" {
                let body = code[0].body_code();
                code = &code[1..];
                body
            } else {
                return Err("hook body".into());
            };
            fn references(t: &Tokens, name: &str) -> bool {
                t.windows(3)
                    .any(|w| s(w, 0) == "$this" && s(w, 1) == "->" && s(w, 2) == name)
                    || t.iter().any(|v| references(v.body(), name))
            }
            backed |= setter && short || references(&body, name);
            let mut ctx = ctx.clone();
            ctx.property = name.to_string();
            ctx.function = format!("${}::{}", name, if setter { "set" } else { "get" });
            ctx.method = format!("{}::{}", ctx.class, ctx.function);
            if decl
                .hooks
                .insert(
                    (name.into(), setter),
                    Rc::new(Accessor {
                        ctx,
                        body: Body::new(body),
                        short,
                        parameter,
                    }),
                )
                .is_some()
            {
                return Err("duplicate hook".into());
            }
        }
        Ok(backed)
    }
    pub(super) fn function(&self, f: &Frame, t: &Tokens, closure: bool) -> R<Rc<Function>> {
        let left = seek(t, "(")?;
        let body = seek(t, "{").or_else(|_| seek(t, ";"))?;
        let mut captures = Vars::new();
        if left >= body {
            return Err("invalid function signature".into());
        }
        if closure {
            if let Ok(i) = seek(t, "use") {
                for param in parts(at(t, i + 1)?.body()) {
                    if param.len() == 2 && s(param, 0) == "&" {
                        let n = s(param, 1);
                        captures.insert(n.into(), lookup(&f.vars, n));
                        continue;
                    }
                    if param.len() != 1 {
                        return Err("reference capture".into());
                    }
                    let n = s(param, 0);
                    captures.insert(
                        n.into(),
                        self.heap
                            .dereference(&lookup(&f.vars, n))
                            .map_err(|_| "closure capture")?
                            .share(),
                    );
                }
            }
            if s(t, 0) != "static" {
                if let Some(v) = f.vars.get("$this") {
                    captures.insert("$this".into(), v.share());
                }
            }
        }
        let visibility = t[..left]
            .iter()
            .map(T::s)
            .find(|n| matches!(*n, "private" | "protected"))
            .unwrap_or("public")
            .into();
        let mut ctx = f.ctx.clone();
        let label = if closure {
            "{closure}"
        } else {
            at(t, left.checked_sub(1).ok_or("function name")?)?.s()
        };
        ctx.function = if closure || ctx.class.is_empty() {
            qualify(&ctx.ns, label)
        } else {
            label.to_owned()
        };
        ctx.method = if closure || ctx.class.is_empty() {
            ctx.function.clone()
        } else {
            format!("{}::{label}", ctx.class)
        };
        Ok(Rc::new(Function {
            ctx,
            attributes: t[..left]
                .iter()
                .filter(|v| v.s() == "[")
                .cloned()
                .collect::<Vec<_>>()
                .into(),
            typed: seek(&t[left + 1..body], ":").is_ok(),
            params: t[left].body_code().into(),
            body: Body::new(t[body].body_code()),
            captures,
            visibility,
        }))
    }
    pub(super) fn declare(&mut self, f: &Frame, h: &Tokens, t: &Tokens) -> R<()> {
        let class = qualify(&f.ctx.ns, at(h, 1)?.s());
        if self.known(&class) {
            return Err(format!("duplicate class {class}"));
        }
        let id = class.to_ascii_lowercase();
        if self.classes.contains_key(&id) {
            return Err(format!("duplicate class {class}"));
        }
        let mut c = Class {
            kind: s(h, 0).into(),
            declared: class.clone(),
            ..Default::default()
        };
        let mut env = Frame {
            ctx: f.ctx.clone(),
            ..Default::default()
        };
        env.ctx.class = class.clone();
        env.ctx.called = class;
        if c.kind == "enum" {
            c.interfaces.push("UnitEnum".into());
            if s(h, 2) == ":" {
                c.interfaces.push("BackedEnum".into())
            }
        }
        let start = seek(h, "implements").unwrap_or(h.len());
        if s(h, 2) == "extends" {
            if start <= 3 {
                return Err("missing parent".into());
            }
            for base in parts(&h[3..start]) {
                let parent = f.ctx.resolve(&spelling(base));
                self.ensure(&parent)?;
                if c.kind == "interface" {
                    c.interfaces.push(parent)
                } else {
                    c.base = parent
                }
            }
        }
        if start < h.len() {
            for item in parts(&h[start + 1..]) {
                let name = f.ctx.resolve(&spelling(item));
                self.ensure(&name)?;
                c.interfaces.push(name)
            }
        }
        for interface in &c.interfaces {
            if let Some(base) = self.classes.get(&interface.to_ascii_lowercase()) {
                for (name, value) in &base.constants {
                    env.declared_constants.insert(name.clone(), value.share());
                    c.constants.insert(name.clone(), value.share());
                }
            }
        }
        let mut declared_methods = HashSet::new();
        let mut i = 0;
        while i < t.len() {
            let a = &t[i..];
            if s(a, 0) == ";" {
                i += 1;
                continue;
            }
            let n = a
                .iter()
                .position(|v| matches!(v.s(), ";" | "{"))
                .ok_or("unterminated class member")?;
            let member = &a[..n];
            if c.kind == "enum" && s(member, 0) == "case" {
                let name = at(member, 1)?.s();
                let mut fields = vec![("name", text(name)?)];
                if s(h, 2) == ":" {
                    if s(member, 2) != "=" {
                        return Err("missing enum backing value".into());
                    }
                    let value = self.eval(&mut env, &member[3..])?;
                    if !matches!(
                        (s(h, 3), &value),
                        ("int", V::Int(_)) | ("string", V::Bytes(_))
                    ) {
                        return Err("enum backing type".into());
                    }
                    fields.push(("value", value));
                } else if member.len() != 2 {
                    return Err("unexpected enum value".into());
                }
                let case = V::Object(self.reflect(&c.declared, &fields)?);
                c.cases.push(name.into());
                env.declared_constants.insert(name.into(), case.share());
                if c.constants.insert(name.into(), case).is_some() {
                    return Err("duplicate case".into());
                }
            } else if let Ok(j) = seek(&member[..seek(member, "=").unwrap_or(n)], "function") {
                let name =
                    s(member, j + 1 + usize::from(s(member, j + 1) == "&")).to_ascii_lowercase();
                if a[n].s() == "{" {
                    let fun = self.function(&env, &a[..=n], false)?;
                    if name == "__construct" {
                        for arg in parts(&fun.params) {
                            if let Some(vis) = arg
                                .iter()
                                .map(T::s)
                                .find(|v| matches!(*v, "public" | "protected" | "private"))
                            {
                                let key = arg
                                    .iter()
                                    .find_map(|v| v.s().strip_prefix('$'))
                                    .ok_or("promotion")?;
                                if c.fields.insert(key.into(), V::Null).is_some() {
                                    return Err("duplicate promoted property".into());
                                }
                                c.field_order.push(key.into());
                                c.visibility.insert(key.into(), vis.into());
                            }
                        }
                    }
                    if !declared_methods.insert(name.clone()) {
                        return Err("duplicate method".into());
                    }
                    c.methods.insert(name, fun);
                } else {
                    c.signatures
                        .insert(name, self.function(&env, &a[..=n], false)?);
                }
            } else if s(member, 0) == "use" {
                for name in parts(&member[1..]) {
                    let name = env.ctx.resolve(&spelling(name));
                    self.ensure(&name)?;
                    let base = self
                        .classes
                        .get(&name.to_ascii_lowercase())
                        .ok_or("trait")?;
                    for (key, fun) in &base.methods {
                        if declared_methods.contains(key) {
                            continue;
                        }
                        let mut ctx = fun.ctx.clone();
                        ctx.class = env.ctx.class.clone();
                        ctx.called = ctx.class.clone();
                        let bound = Function {
                            ctx,
                            attributes: fun.attributes.clone(),
                            typed: fun.typed,
                            params: fun.params.clone(),
                            body: fun.body.clone(),
                            captures: Vars::new(),
                            visibility: fun.visibility.clone(),
                        };
                        if c.methods.insert(key.clone(), Rc::new(bound)).is_some() {
                            return Err(format!("unresolved trait conflict {key}"));
                        }
                    }
                    for ((key, write), a) in &base.hooks {
                        let mut ctx = a.ctx.clone();
                        ctx.class = env.ctx.class.clone();
                        ctx.called = ctx.class.clone();
                        c.hooks.insert(
                            (key.clone(), *write),
                            Rc::new(Accessor {
                                ctx,
                                body: a.body.clone(),
                                parameter: a.parameter.clone(),
                                short: a.short,
                            }),
                        );
                    }
                    for (k, v) in &base.constants {
                        c.constants.insert(k.clone(), v.share());
                        env.declared_constants.insert(k.clone(), v.share());
                    }
                    for k in &base.static_order {
                        let v = &base.statics[k];
                        c.static_order.push(k.clone());
                        c.statics.insert(k.clone(), v.share());
                    }
                    for (k, v) in &base.visibility {
                        c.visibility.insert(k.clone(), v.clone());
                    }
                    for k in &base.field_order {
                        let v = &base.fields[k];
                        c.fields.insert(k.clone(), v.share());
                        c.field_order.push(k.clone());
                        if let Some(vis) = base.visibility.get(k) {
                            c.visibility.insert(k.clone(), vis.clone());
                        }
                    }
                }
            } else {
                let head = &member[..seek(member, "=").unwrap_or(n)];
                let member_end = n;
                for member in parts(member) {
                    let n = member.len();
                    let eq = seek(member, "=").unwrap_or(n);
                    let value = if eq < n {
                        self.eval(&mut env, &member[eq + 1..])?
                    } else {
                        V::Null
                    };
                    let name = at(member, eq.checked_sub(1).ok_or("field")?)?.s();
                    if seek(head, "const").is_ok() {
                        env.declared_constants.insert(name.into(), value.share());
                        c.constants.insert(name.into(), value);
                    } else if let Some(k) = name.strip_prefix('$') {
                        let vis = head
                            .iter()
                            .map(T::s)
                            .find(|v| matches!(*v, "private" | "protected"))
                            .unwrap_or("public");
                        c.visibility.insert(k.into(), vis.into());
                        if a[member_end].s() == "{"
                            && !Self::accessors(&mut c, &env.ctx, k, a[member_end].body())?
                        {
                            continue;
                        }
                        let fields = if seek(head, "static").is_ok() {
                            c.static_order.push(k.into());
                            &mut c.statics
                        } else {
                            c.field_order.push(k.into());
                            &mut c.fields
                        };
                        if fields.insert(k.into(), value).is_some() {
                            return Err("duplicate field".into());
                        }
                    } else {
                        return Err(format!("unsupported declaration {name}"));
                    }
                }
            }
            i += n + 1;
        }
        if self.classes.insert(id, c).is_some() {
            return Err("recursive class declaration".into());
        }
        Ok(())
    }
    pub(super) fn known(&self, name: &str) -> bool {
        self.known_id(&name.to_ascii_lowercase())
    }
    fn known_id(&self, id: &str) -> bool {
        self.aliases.contains_key(id)
            || self.classes.contains_key(id)
            || matches!(
                id,
                "closure"
                    | "reflectionfunction"
                    | "reflectionproperty"
                    | "reflectionclass"
                    | "reflectionmethod"
                    | "reflectionparameter"
                    | "reflectionnamedtype"
                    | "reflectionattribute"
                    | "locale"
                    | "datetime"
                    | "datetimeimmutable"
                    | "datetimeinterface"
                    | "datetimezone"
                    | "dateperiod"
                    | "dateinterval"
                    | "unitenum"
                    | "backedenum"
                    | "weakreference"
                    | "stdclass"
                    | "exception"
                    | "runtimeexception"
                    | "logicexception"
                    | "error"
                    | "invalidargumentexception"
                    | "throwable"
                    | "weakmap"
                    | "splobjectstorage"
                    | "splfixedarray"
                    | "arrayaccess"
                    | "filteriterator"
                    | "recursiveiterator"
                    | "recursivedirectoryiterator"
                    | "recursiveiteratoriterator"
                    | "iteratoriterator"
                    | "splfileinfo"
                    | "outeriterator"
                    | "generator"
                    | "arrayiterator"
                    | "emptyiterator"
                    | "iteratoraggregate"
                    | "countable"
                    | "stringable"
                    | "traversable"
                    | "jsonserializable"
                    | "iterator"
            )
    }
    pub(super) fn autoload(&mut self, name: &str) -> R<()> {
        let id = name.to_ascii_lowercase();
        if self.known_id(&id) || !self.autoloading.insert(id.clone()) {
            return Ok(());
        }
        let calls: Vec<_> = self.stack.iter().map(V::share).collect();
        for cb in calls {
            self.invoke(&cb, vec![text(name)?])?;
            if self.known(name) {
                break;
            }
        }
        self.autoloading.remove(&id);
        Ok(())
    }
    pub(super) fn ensure(&mut self, name: &str) -> R<()> {
        if self.known(name) {
            return Ok(());
        }
        self.autoload(name)?;
        if !self.known(name) {
            return Err(format!("class unavailable {name}"));
        }
        Ok(())
    }
    pub(super) fn object_class(&self, obj: &V) -> R<String> {
        match obj {
            V::Object(o) => self.objects.get(o).cloned().ok_or_else(|| "object class".into()),
            V::Bytes(_) => Ok(string(obj)?.trim_start_matches('\\').to_owned()),
            _ => Err(format!("invalid receiver {}", obj.kind())),
        }
    }
    pub(super) fn is_a(&self, class: &str, name: &str) -> bool {
        let target = (!self.aliases.is_empty())
            .then(|| self.aliases.get(&name.to_ascii_lowercase()))
            .flatten();
        let name = target.map_or(name, String::as_str);
        if class.eq_ignore_ascii_case(name) {
            return true;
        }
        let walk = || {
            let mut queue = vec![class];
            let mut visited = HashSet::new();
            while let Some(x) = queue.pop() {
                if x.eq_ignore_ascii_case(name) {
                    return true;
                }
                let key = x.to_ascii_lowercase();
                match key.as_str() {
                    "weakmap" | "splobjectstorage" | "splfixedarray" => {
                        queue.extend(["ArrayAccess", "Countable"])
                    }
                    "datetime" | "datetimeimmutable" => queue.push("DateTimeInterface"),
                    "exception" | "error" => queue.push("Throwable"),
                    "runtimeexception" | "logicexception" => queue.push("Exception"),
                    "invalidargumentexception" => queue.push("LogicException"),
                    _ => {}
                }
                if matches!(
                    key.as_str(),
                    "recursiveiterator"
                        | "recursivedirectoryiterator"
                        | "filteriterator"
                        | "recursiveiteratoriterator"
                        | "iteratoriterator"
                ) {
                    queue.push("Iterator")
                }
                if key == "recursivedirectoryiterator" {
                    queue.push("RecursiveIterator")
                }
                if matches!(
                    key.as_str(),
                    "generator" | "arrayiterator" | "emptyiterator"
                ) {
                    queue.push("Iterator");
                }
                if matches!(key.as_str(), "iterator" | "iteratoraggregate") {
                    queue.push("Traversable");
                }
                let decl = self.classes.get(&key);
                if !visited.insert(key) {
                    continue;
                }
                if let Some(c) = decl {
                    if !c.base.is_empty() {
                        queue.push(&c.base)
                    }
                    queue.extend(c.interfaces.iter().map(String::as_str))
                }
            }
            false
        };
        if self.predict {
            self.types.resolve(self.classes.len(), class, name, walk)
        } else {
            walk()
        }
    }
    pub(super) fn method(&self, name: &str, method: &str) -> Option<Rc<Function>> {
        self.method_by_id(&name.to_ascii_lowercase(), method)
    }
    fn method_by_id(&self, id: &str, method: &str) -> Option<Rc<Function>> {
        let mut c = self.classes.get(id)?;
        let method = method.to_ascii_lowercase();
        loop {
            if let Some(r) = c.methods.get(&method) {
                return Some(r.clone());
            }
            if c.base.is_empty() {
                return None;
            }
            c = self.classes.get(&c.base.to_ascii_lowercase())?;
        }
    }
    pub(super) fn spl_constant(&self, class: &str, name: &str) -> Option<i64> {
        if !matches!(
            name,
            "SKIP_DOTS"
                | "UNIX_PATHS"
                | "FOLLOW_SYMLINKS"
                | "CURRENT_AS_PATHNAME"
                | "CURRENT_AS_SELF"
                | "LEAVES_ONLY"
                | "SELF_FIRST"
                | "CHILD_FIRST"
        ) {
            return None;
        }
        if self.is_a(class, "RecursiveDirectoryIterator") {
            match name {
                "SKIP_DOTS" => Some(4096),
                "UNIX_PATHS" => Some(8192),
                "FOLLOW_SYMLINKS" => Some(16384),
                "CURRENT_AS_PATHNAME" => Some(32),
                "CURRENT_AS_SELF" => Some(16),
                _ => None,
            }
        } else if class.eq_ignore_ascii_case("RecursiveIteratorIterator") {
            match name {
                "LEAVES_ONLY" => Some(0),
                "SELF_FIRST" => Some(1),
                "CHILD_FIRST" => Some(2),
                _ => None,
            }
        } else {
            None
        }
    }
    fn init_fields(&mut self, obj: ObjectId, name: &str) -> R<()> {
        let mut chain = vec![];
        let mut id = name.to_ascii_lowercase();
        while let Some(c) = self.classes.get(&id) {
            if c.kind != "class" {
                return Err("not a concrete class".into());
            }
            chain.push(c);
            id = c.base.to_ascii_lowercase();
        }
        for c in chain.into_iter().rev() {
            for k in &c.field_order {
                let v = &c.fields[k];
                self.heap
                    .set_property(obj, &bytes(k)?, v)
                    .map_err(|_| "field limit")?
            }
        }
        Ok(())
    }
    pub(super) fn initialize_ghost(&mut self, o: ObjectId) -> R<()> {
        if let Some(callback) = self.ghosts.remove(&o) {
            match self.invoke(&callback, vec![V::Object(o)]) {
                Ok(V::Null) => {}
                Ok(_) => return Err("ghost initializer must return null".into()),
                Err(e) => {
                    self.ghosts.insert(o, callback);
                    return Err(e);
                }
            }
        }
        Ok(())
    }
    pub(super) fn new_object(&mut self, name: &str, args: Vec<V>) -> R<V> {
        self.ensure(name)?;
        let alias = self.aliases.get(&name.to_ascii_lowercase()).cloned();
        let name = alias.as_deref().unwrap_or(name);
        if matches!(
            name.to_ascii_lowercase().as_str(),
            "datetimeinterface" | "dateperiod" | "dateinterval"
        ) {
            return Err("native date construction unsupported".into());
        }
        let obj = self.heap.object().map_err(|_| "object limit")?;
        self.objects.insert(obj, name.into());
        if name.eq_ignore_ascii_case("WeakReference") {
            return Err("weak references require create".into());
        }
        if name.eq_ignore_ascii_case("SplFixedArray") {
            let size = match args.first() {
                None => 0,
                Some(V::Int(n)) if (0..=16384).contains(n) => *n,
                _ => return Err("invalid fixed array size".into()),
            };
            self.iterators
                .insert(obj, ((0..size).map(|i| (V::Int(i), V::Null)).collect(), 0));
            return Ok(V::Object(obj));
        }
        if name.eq_ignore_ascii_case("WeakMap") || name.eq_ignore_ascii_case("SplObjectStorage") {
            self.object_maps.insert(obj, Map::new());
            return Ok(V::Object(obj));
        }
        if matches!(
            name.to_ascii_lowercase().as_str(),
            "arrayiterator" | "emptyiterator"
        ) {
            let items = if let Some(a) = args.first() {
                values(a)?
            } else {
                vec![]
            };
            self.iterators.insert(obj, (items, 0));
            return Ok(V::Object(obj));
        }
        if name.eq_ignore_ascii_case("ReflectionProperty") {
            let class = self.object_class(args.first().ok_or("class name")?)?;
            self.ensure(&class)?;
            let key = string(args.get(1).ok_or("property name")?)?;
            let mut owner = class.clone();
            while let Some(decl) = self.classes.get(&owner.to_ascii_lowercase()) {
                if decl.fields.contains_key(&key) || decl.statics.contains_key(&key) {
                    break;
                }
                owner = decl.base.clone()
            }
            if !self.classes.contains_key(&owner.to_ascii_lowercase())
                && !(self.is_a(&owner, "Throwable")
                    && matches!(
                        key.as_str(),
                        "message" | "code" | "file" | "line" | "trace" | "previous" | "string"
                    ))
            {
                return Err("unknown reflected property".into());
            }
            for (k, v) in [("name", key), ("class", owner)] {
                self.heap
                    .set_property(obj, &bytes(k)?, &text(&v)?)
                    .map_err(|_| "reflection property")?;
            }
            return Ok(V::Object(obj));
        }
        if name.eq_ignore_ascii_case("ReflectionMethod") {
            let class = self.object_class(args.first().ok_or("method class")?)?;
            self.ensure(&class)?;
            let key = string(args.get(1).ok_or("method name")?)?;
            let fun = self
                .method(&class, &key)
                .or_else(|| {
                    self.classes
                        .get(&class.to_ascii_lowercase())?
                        .signatures
                        .get(&key.to_ascii_lowercase())
                        .cloned()
                })
                .ok_or("unknown reflected method")?;
            for (k, v) in [("name", &fun.ctx.function), ("class", &fun.ctx.class)] {
                self.heap
                    .set_property(obj, &bytes(k)?, &text(v)?)
                    .map_err(|_| "reflection method")?;
            }
            self.reflections.insert(obj, fun);
            return Ok(V::Object(obj));
        }
        if name.eq_ignore_ascii_case("ReflectionClass") {
            let subject = self.object_class(args.first().ok_or("reflection argument")?)?;
            self.ensure(&subject)?;
            self.heap
                .set_property(obj, &bytes("name")?, &text(&subject)?)
                .map_err(|_| "reflection name")?;
            self.reflected_classes.insert(
                obj,
                self.classes
                    .get(&subject.to_ascii_lowercase())
                    .map_or(subject.clone(), |c| c.declared.clone()),
            );
            return Ok(V::Object(obj));
        }
        if name.eq_ignore_ascii_case("ReflectionFunction") {
            let Some(V::Object(o)) = args.first() else {
                return Err("reflection needs closure".into());
            };
            let fun = self.closures.get(o).ok_or("not a closure")?;
            self.heap
                .set_property(obj, &bytes("name")?, &text(&fun.ctx.function)?)
                .map_err(|_| "reflection name")?;
            self.reflections
                .insert(obj, self.closures.get(o).ok_or("not a closure")?.clone());
            return Ok(V::Object(obj));
        }
        self.construct_instance(obj, name, args)
    }

    pub(super) fn construct_instance(&mut self, obj: ObjectId, name: &str, args: Vec<V>) -> R<V> {
        self.init_fields(obj, name)?;
        if self.is_a(name, "Throwable") {
            if let Some(v) = args.first() {
                self.heap
                    .set_property(obj, &bytes("message")?, v)
                    .map_err(|_| "exception message")?;
            }
        }
        if let Some(fun) = self.method(name, "__construct") {
            self.call(fun, name, Some(obj), args)?;
        } else if self.is_a(name, "DateTimeZone") {
            self.zone_call(obj, "__construct", &args)?;
        } else if self.is_a(name, "DateTimeInterface") {
            self.date_call(obj, "__construct", &args)?;
        } else if let Some(base) = self.spl_base(name) {
            self.spl_construct(obj, base, args)?;
        }
        Ok(V::Object(obj))
    }
    pub(super) fn call(
        &mut self,
        fun: Rc<Function>,
        class: &str,
        obj: Option<ObjectId>,
        args: Vec<V>,
    ) -> R<V> {
        let mut f = Frame {
            ctx: fun.ctx.clone(),
            args,
            ..Default::default()
        };
        if !class.is_empty() && f.ctx.called != class {
            f.ctx.called = class.into()
        }
        for (k, v) in &fun.captures {
            f.vars.insert(k.clone(), v.share());
        }
        if let Some(o) = obj {
            f.vars.insert("$this".into(), V::Object(o));
        }
        for (i, slot) in fun.params.slots().iter().enumerate() {
            let n = fun.params[slot.name.ok_or("parameter name")?].s();
            let v = if slot.variadic {
                self.list(f.args.get(i..).unwrap_or(&[]))?
            } else if let Some(v) = f.args.get(i).filter(|v| !matches!(v, V::Undefined)) {
                v.share()
            } else if let Some(default) = &slot.default {
                self.eval(&mut f, &fun.params[default.clone()])?
            } else {
                return Err(format!("required parameter {n}"));
            };
            if slot.promoted {
                let o = obj.ok_or("promoted parameter without instance")?;
                self.heap
                    .set_property(o, &bytes(n.trim_start_matches('$'))?, &v)
                    .map_err(|_| "parameter promotion")?;
            }
            f.vars.insert(n.into(), v);
        }
        if fun.body.is_generator() {
            return self.generator(f, fun.body.code.clone());
        }
        match self.block(&mut f, &fun.body.code)? {
            Flow::Next => Ok(V::Null),
            Flow::Return(v) => Ok(v),
            _ => Err("function flow".into()),
        }
    }
    pub(super) fn dispatch(
        &mut self,
        caller: &Frame,
        target: &V,
        name: &str,
        args: Vec<V>,
    ) -> R<V> {
        self.dispatch_scope(caller, target, name, args, false, None, None)
    }
    pub(super) fn dispatch_scope(
        &mut self,
        caller: &Frame,
        target: &V,
        name: &str,
        args: Vec<V>,
        forward_scope: bool,
        site: Option<u32>,
        predicted: Option<Rc<predictor::Target>>,
    ) -> R<V> {
        // Keep native dispatch, scope and visibility checks on every call.
        // A positive prediction can only come from a published ordinary class.
        let predicted = predicted.as_deref().filter(|p| {
            matches!(target, V::Object(id) if self.objects.get(id) == Some(&p.class))
        });
        let fallback;
        let class = if let Some(hit) = predicted {
            &hit.class
        } else {
            fallback = self.object_class(target)?;
            &fallback
        };
        let class_id = predicted.is_none().then(|| class.to_ascii_lowercase());
        let declared = class_id.as_ref().and_then(|id| self.classes.get(id));
        if let Some(c) = declared.filter(|c| c.kind == "enum") {
            if name.eq_ignore_ascii_case("cases") {
                return self.list(
                    &c.cases
                        .iter()
                        .map(|n| c.constants[n].share())
                        .collect::<Vec<_>>(),
                );
            }
            if name.eq_ignore_ascii_case("from") || name.eq_ignore_ascii_case("tryfrom") {
                let value = args.first().ok_or("missing enum value")?;
                for key in &c.cases {
                    let V::Object(id) = c.constants[key] else {
                        return Err("enum case".into());
                    };
                    let v = self
                        .heap
                        .property(id, b"value")
                        .map_err(|_| "enum property")?
                        .ok_or("unbacked enum")?;
                    if yes(&expr::binary("===", value, v)?)? {
                        return Ok(V::Object(id));
                    }
                }
                return if name.eq_ignore_ascii_case("tryfrom") {
                    Ok(V::Null)
                } else {
                    Err("unknown enum value".into())
                };
            }
        }
        if class.eq_ignore_ascii_case("WeakReference") {
            if name == "create" {
                let Some(V::Object(id)) = args.first() else {
                    return Err("weak target".into());
                };
                if let Some((r, _)) = self.weak_refs.iter().find(|(_, v)| *v == id) {
                    return Ok(V::Object(*r));
                }
                let r = self.reflect("WeakReference", &[])?;
                self.weak_refs.insert(r, *id);
                return Ok(V::Object(r));
            }
            if name == "get" {
                let V::Object(o) = target else {
                    return Err("weak receiver".into());
                };
                return Ok(self
                    .weak_refs
                    .get(o)
                    .filter(|id| self.heap.is_live(**id))
                    .map_or(V::Null, |id| V::Object(*id)));
            }
        }
        if let V::Object(o) = target {
            if let Some(map) = self.object_maps.get_mut(o) {
                if name == "count" {
                    return Ok(V::Int(map.len() as i64));
                }
                let Some(V::Object(k)) = args.first() else {
                    return Err("expected weak key".into());
                };
                return match name {
                    "offsetGet" => map
                        .get(k)
                        .map(|(_, v, _)| v.share())
                        .ok_or_else(|| "missing weak key".into()),
                    "offsetExists" | "contains" => Ok(V::Bool(map.contains_key(k))),
                    "offsetSet" | "attach" => {
                        let key = V::Object(*k);
                        let order = map.get(k).map_or(usize::MAX - self.work, |v| v.2);
                        map.insert(*k, (key, args.get(1).map_or(V::Null, V::share), order));
                        Ok(V::Null)
                    }
                    "offsetUnset" | "detach" => {
                        map.remove(k);
                        Ok(V::Null)
                    }
                    _ => Err("weak map method".into()),
                };
            }
            if name == "getMessage" && self.is_a(&class, "Throwable") {
                return match self.heap.property(*o, b"message").map_err(|_| "message")? {
                    Some(v) => Ok(v.share()),
                    None => text(""),
                };
            }
            if class == "ReflectionProperty" {
                let key = string(
                    self.heap
                        .property(*o, b"name")
                        .map_err(|_| "property name")?
                        .ok_or("reflection property")?,
                )?;
                if name == "getName" {
                    return text(&key);
                }
                let Some(V::Object(receiver)) = args.first() else {
                    return Err("object for property".into());
                };
                if name == "setValue" {
                    self.heap
                        .set_property(
                            *receiver,
                            &bytes(&key)?,
                            args.get(1).ok_or("property value")?,
                        )
                        .map_err(|_| "property write")?;
                    return Ok(V::Null);
                }
                if name == "getValue" {
                    return Ok(self
                        .heap
                        .property(*receiver, key.as_bytes())
                        .map_err(|_| "property read")?
                        .map_or(V::Null, V::share));
                }
            }
            if class == "Generator" || self.iterators.contains_key(o) {
                return self.iterator_method(*o, name, args);
            }
            if let Some((fun, i)) = self.parameters.get(o).cloned() {
                return self.parameter(fun, i, name, &args);
            }
            if class == "ReflectionNamedType"
                && matches!(name, "getName" | "isBuiltin" | "allowsNull")
            {
                let key = match name {
                    "getName" => "name",
                    "isBuiltin" => "builtin",
                    _ => "nullable",
                };
                return Ok(self
                    .heap
                    .property(*o, key.as_bytes())
                    .map_err(|_| "reflection type")?
                    .ok_or("uninitialized type")?
                    .share());
            }
            if let Some(subject) = self.reflected_classes.get(o) {
                let (ns, short) = subject.rsplit_once('\\').unwrap_or(("", subject.as_str()));
                return match name {
                    "newInstanceWithoutConstructor" if self.is_a(subject, "UnitEnum") => {
                        self.raise_error(format!("Cannot instantiate enum {subject}"))
                    }
                    "getConstants" if self.is_a(subject, "UnitEnum") => {
                        let decl = self
                            .classes
                            .get(&subject.to_ascii_lowercase())
                            .ok_or("reflected enum")?;
                        if decl.cases.len() != decl.constants.len() {
                            return Err("mixed constant order".into());
                        }
                        let mut out = self.array();
                        for key in &decl.cases {
                            out.set(Key::bytes(key.as_bytes()), decl.constants[key].share())
                                .map_err(|_| "constant list")?;
                        }
                        Ok(V::Array(out))
                    }
                    "isEnum" => Ok(V::Bool(self.is_a(subject, "UnitEnum"))),
                    "newLazyGhost" if args.len() == 1 => {
                        let class = subject.clone();
                        if !self
                            .classes
                            .get(&class.to_ascii_lowercase())
                            .is_some_and(|c| c.kind == "class" && !c.is_abstract)
                            || !self.callable(&args[0])
                        {
                            return Err("invalid lazy ghost".into());
                        }
                        let id = self.reflect(&class, &[])?;
                        self.init_fields(id, &class)?;
                        self.ghosts.insert(id, args[0].share());
                        Ok(V::Object(id))
                    }
                    "isUninitializedLazyObject" => Ok(V::Bool(
                        matches!(args.first(),Some(V::Object(id)) if self.ghosts.contains_key(id)),
                    )),
                    "implementsInterface" => Ok(V::Bool(
                        self.is_a(subject, &string(args.first().ok_or("interface name")?)?),
                    )),
                    "isInstantiable" => Ok(V::Bool(
                        self.classes
                            .get(&subject.to_ascii_lowercase())
                            .is_some_and(|c| c.kind == "class" && !c.is_abstract)
                            && self
                                .method(subject, "__construct")
                                .is_none_or(|m| m.visibility == "public"),
                    )),
                    "isAbstract" => Ok(V::Bool(
                        self.classes
                            .get(&subject.to_ascii_lowercase())
                            .is_some_and(|c| c.is_abstract),
                    )),
                    "getConstructor" => {
                        let Some(ctor) = self.method(subject, "__construct") else {
                            return Ok(V::Null);
                        };
                        let id =
                            self.reflect("ReflectionMethod", &[("name", text("__construct")?)])?;
                        self.reflections.insert(id, ctor);
                        Ok(V::Object(id))
                    }
                    "getAttributes" => {
                        let attrs = self
                            .classes
                            .get(&subject.to_ascii_lowercase())
                            .ok_or("reflection class")?
                            .attributes
                            .clone();
                        self.attributes(&attrs, &args)
                    }
                    "getParentClass" => {
                        let Some(c) = self
                            .classes
                            .get(&subject.to_ascii_lowercase())
                            .filter(|c| !c.base.is_empty())
                        else {
                            return Ok(V::Bool(false));
                        };
                        self.new_object("ReflectionClass", vec![text(&c.base)?])
                    }
                    "getName" => text(subject),
                    "getShortName" => text(short),
                    "getNamespaceName" => text(ns),
                    "inNamespace" => Ok(V::Bool(!ns.is_empty())),
                    "hasMethod" => Ok(V::Bool(
                        self.method(subject, &string(args.first().ok_or("method")?)?)
                            .is_some(),
                    )),
                    _ => Err(format!("ReflectionClass::{name} unsupported")),
                };
            }
            if let Some(fun) = self.reflections.get(o).cloned() {
                if name == "getAttributes" {
                    return self.attributes(&fun.attributes, &args);
                }
                if name == "isAnonymous" {
                    return Ok(V::Bool(fun.ctx.function.ends_with("{closure}")));
                }
                if name == "getName" {
                    return text(&fun.ctx.function);
                }
                if name == "getClosureCalledClass" {
                    return if fun.ctx.called.is_empty() {
                        Ok(V::Null)
                    } else {
                        self.new_object("ReflectionClass", vec![text(&fun.ctx.called)?])
                    };
                }
                if name == "getClosureScopeClass" {
                    return if fun.ctx.class.is_empty() {
                        Ok(V::Null)
                    } else {
                        self.new_object("ReflectionClass", vec![text(&fun.ctx.class)?])
                    };
                }
                if name == "hasReturnType" {
                    return Ok(V::Bool(fun.typed));
                }
                if name == "isGenerator" {
                    return Ok(V::Bool(fun.body.is_generator()));
                }
                if name == "getParameters" {
                    let mut out = self.array();
                    for (i, slot) in fun.params.slots().iter().enumerate() {
                        let key = &fun.params[slot.name.ok_or("parameter name")?].s()[1..];
                        let id = self.reflect("ReflectionParameter", &[("name", text(key)?)])?;
                        self.parameters.insert(id, (fun.clone(), i));
                        out.append(V::Object(id)).map_err(|_| "parameter list")?;
                    }
                    return Ok(V::Array(out));
                }
                if name == "getNumberOfParameters" {
                    return Ok(V::Int(fun.params.slots().len() as i64));
                }
            }
        }
        if class.eq_ignore_ascii_case("Locale") && !self.classes.contains_key("locale") {
            if name.eq_ignore_ascii_case("getDefault") && args.is_empty() {
                return text(&self.locale);
            }
            if name.eq_ignore_ascii_case("setDefault") && args.len() == 1 {
                let value = string(&args[0])?;
                if value.len() > 156
                    || value.is_empty()
                    || !value
                        .bytes()
                        .all(|x| x.is_ascii_alphanumeric() || b"_-".contains(&x))
                {
                    return Err("unsupported locale".into());
                }
                self.locale = value;
                return Ok(V::Bool(true));
            }
        }
        if class.eq_ignore_ascii_case("Closure") && name.eq_ignore_ascii_case("fromCallable") {
            let cb = args.first().ok_or("callable required")?;
            if let V::Object(id) = cb {
                if self.closures.contains_key(id) {
                    return Ok(cb.share());
                }
            }
            let (target, method) = if let V::Array(a) = cb {
                (
                    a.get(&Key::int(0)).ok_or("missing receiver")?,
                    string(a.get(&Key::int(1)).ok_or("missing name")?)?,
                )
            } else {
                (cb, "__invoke".to_string())
            };
            let source = self.object_class(target)?;
            let fun = self
                .method(&source, &method)
                .ok_or_else(|| format!("not callable {source}::{method}"))?;
            if fun.visibility != "public"
                && caller.ctx.class != fun.ctx.class
                && !(fun.visibility == "protected"
                    && (self.is_a(&caller.ctx.class, &fun.ctx.class)
                        || self.is_a(&fun.ctx.class, &caller.ctx.class)))
            {
                return Err("callable visibility".into());
            }
            let mut ctx = fun.ctx.clone();
            ctx.called = source;
            let mut captures = Vars::new();
            if matches!(target, V::Object(_)) {
                captures.insert("$this".into(), target.share());
            }
            return self.closure(Rc::new(Function {
                ctx,
                captures,
                attributes: fun.attributes.clone(),
                typed: fun.typed,
                params: fun.params.clone(),
                body: fun.body.clone(),
                visibility: "public".into(),
            }));
        }
        if class.eq_ignore_ascii_case("Closure") && name.eq_ignore_ascii_case("bind") {
            let Some(V::Object(id)) = args.first() else {
                return Err("closure binding".into());
            };
            let original = self.closures.get(id).ok_or("missing closure")?;
            let mut ctx = original.ctx.clone();
            if let Some(scope) = args.get(2) {
                ctx.class = if matches!(scope, V::Object(_)) {
                    self.object_class(scope)?
                } else {
                    string(scope)?
                };
                ctx.called = ctx.class.clone()
            }
            let mut captures = Vars::new();
            for (k, v) in &original.captures {
                if k != "$this" {
                    captures.insert(k.clone(), v.share());
                }
            }
            if let Some(V::Object(o)) = args.get(1) {
                captures.insert("$this".into(), V::Object(*o));
            }
            return self.closure(Rc::new(Function {
                ctx,
                captures,
                attributes: original.attributes.clone(),
                typed: original.typed,
                params: original.params.clone(),
                body: original.body.clone(),
                visibility: "public".into(),
            }));
        }
        let ordinary = declared.is_some_and(|c| c.kind == "class");
        if predicted.is_none() && declared.is_none() {
            self.ensure(&class)?;
        }
        let obj = if let V::Object(o) = target {
            Some(*o)
        } else {
            None
        };
        let resolved = match predicted {
            Some(entry) => Some(entry.fun.clone()),
            None => {
                let fun = self.method_by_id(class_id.as_deref().ok_or("method class")?, name);
                if ordinary && obj.is_some() {
                    if let (Some(site), Some(fun)) = (site, &fun) {
                        self.methods.train(site, &class, name, fun);
                    }
                }
                fun
            }
        };
        if resolved.is_none() {
            if matches!(name, "__construct" | "getName") && self.is_a(&class, "DateTimeZone") {
                let id = obj
                    .or_else(|| match caller.vars.get("$this") {
                        Some(V::Object(id)) if self.is_a(&caller.ctx.class, &class) => Some(*id),
                        _ => None,
                    })
                    .ok_or("timezone receiver")?;
                return self.zone_call(id, name, &args);
            }
            if matches!(
                name,
                "__construct" | "getLastErrors" | "getTimestamp" | "format" | "setTimezone"
            ) && self.is_a(&class, "DateTimeInterface")
            {
                if name == "getLastErrors" {
                    return Ok(V::Bool(false));
                }
                let id = obj
                    .or_else(|| match caller.vars.get("$this") {
                        Some(V::Object(id)) if self.is_a(&caller.ctx.class, &class) => Some(*id),
                        _ => None,
                    })
                    .ok_or("date receiver")?;
                return self.date_call(id, name, &args);
            }
            if let Some(base) = self.spl_base(&class) {
                let id = obj
                    .or_else(|| match caller.vars.get("$this") {
                        Some(V::Object(id)) if self.is_a(&caller.ctx.class, &class) => Some(*id),
                        _ => None,
                    })
                    .ok_or("SPL receiver")?;
                if name == "__construct" {
                    self.spl_construct(id, base, args)?;
                    return Ok(V::Null);
                }
                return self.spl_call(id, base, name, args);
            }
        }
        if let Some(fun) = resolved {
            if fun.visibility != "public"
                && !caller.ctx.class.eq_ignore_ascii_case(&fun.ctx.class)
                && !(fun.visibility == "protected"
                    && (self.is_a(&caller.ctx.class, &fun.ctx.class)
                        || self.is_a(&fun.ctx.class, &caller.ctx.class)))
            {
                return Err(format!("inaccessible method {class}::{name}"));
            }
            let forwarded = obj.or_else(|| match caller.vars.get("$this") {
                Some(V::Object(o)) if self.is_a(&caller.ctx.class, &class) => Some(*o),
                _ => None,
            });
            let called: &str = if (forward_scope || forwarded.is_some()) && obj.is_none() {
                &caller.ctx.called
            } else {
                &class
            };
            self.call(fun, called, forwarded, args)
        } else if let Some(fun) = self.method(
            &class,
            if obj.is_some() {
                "__call"
            } else {
                "__callStatic"
            },
        ) {
            self.call(fun, &class, obj, vec![text(name)?, self.list(&args)?])
        } else {
            Err(format!("missing method {class}::{name}"))
        }
    }
    pub(super) fn closure(&mut self, fun: Rc<Function>) -> R<V> {
        let id = self.heap.object().map_err(|_| "closure limit")?;
        self.objects.insert(id, "Closure".into());
        self.closures.insert(id, fun);
        Ok(V::Object(id))
    }
    pub(super) fn invoke(&mut self, cb: &V, args: Vec<V>) -> R<V> {
        let f = Frame::default();
        match cb {
            V::Object(id) => {
                if let Some((ctx, name)) = self.named_callbacks.get(id).cloned() {
                    self.named(
                        &Frame {
                            ctx,
                            ..Default::default()
                        },
                        &name,
                        args,
                    )
                } else if let Some(fun) = self.closures.get(id) {
                    self.call(fun.clone(), "", None, args)
                } else {
                    self.dispatch(&f, cb, "__invoke", args)
                }
            }
            V::Array(a) => self.dispatch(
                &f,
                a.get(&Key::int(0)).ok_or("callback receiver")?,
                &string(a.get(&Key::int(1)).ok_or("callback name")?)?,
                args,
            ),
            V::Bytes(_) => self.named(&f, &string(cb)?, args),
            _ => Err("not callable".into()),
        }
    }
}
