use super::*;
// PHP names are ASCII case-insensitive. Already normalized lookup keys
// can borrow their input rather than allocate another string.
fn lookup_key(name: &str) -> std::borrow::Cow<'_, str> {
    if name.bytes().any(|byte| byte.is_ascii_uppercase()) {
        std::borrow::Cow::Owned(name.to_ascii_lowercase())
    } else {
        std::borrow::Cow::Borrowed(name)
    }
}

impl Request {
    pub(super) fn function(&mut self, f: &Frame, t: &Tokens, closure: bool) -> R<Rc<Function>> {
        let left = seek(t, "(")?;
        let body = seek(t, "{").or_else(|_| seek(t, ";"))?;
        let mut captures = Vars::new();
        let mut capture_order = Vec::new();
        if left >= body {
            return Err("invalid function signature".into());
        }
        if closure {
            if let Ok(i) = seek(t, "use") {
                for param in parts(at(t, i + 1)?.body()) {
                    if param.len() == 2 && s(param, 0) == "&" {
                        let n = s(param, 1);
                        captures.insert(n.into(), f.vars.snapshot(n));
                        capture_order.push(n.into());
                        continue;
                    }
                    if param.len() != 1 {
                        return Err("reference capture".into());
                    }
                    let n = s(param, 0);
                    capture_order.push(n.into());
                    captures.insert(
                        n.into(),
                        self.heap
                            .dereference(&f.vars.snapshot(n))
                            .map_err(|_| "closure capture")?
                            .share(),
                    );
                }
            }
            if !t[..left].iter().any(|token|token.s()=="static") {
                if let Some(v) = f.vars.get("$this") {
                    captures.insert("$this".into(), v.share());
                }
            }
        }
        let mut attributes = Vec::new();
        let mut visibility = None;
        for token in &t[..left] {
            match token.s() {
                "[" => attributes.push(token.clone()),
                v @ ("private" | "protected") if visibility.is_none() => visibility = Some(v),
                _ => {}
            }
        }
        let visibility = visibility.unwrap_or("public").into();
        let mut ctx = f.ctx.clone();
        ctx.declaration_line = t[..left].iter().find(|t| t.s() == "function").and_then(T::source_line);
        ctx.closing_line = self.call_trace.block_end(&f.ctx, t[body].pos).or(ctx.declaration_line);
        ctx.alias_name = None;
        ctx.doc_comment = t[..left].iter().filter_map(|token| self.call_trace.doc_comment(&f.ctx, token.pos)).last();
        ctx.static_function = t[..left].iter().any(|token| token.s() == "static");
        ctx.final_function = t[..left].iter().any(|token| token.s() == "final");
        ctx.method_closure = false;
        ctx.function_closure = false;
        ctx.returns_ref = t[..left].windows(2).any(|pair| pair[0].s()=="function" && pair[1].s()=="&");
        if closure {
            ctx.property.clear();
            ctx.closure_container = super::closure_debug::lexical_owner(&f.ctx);
        } else {
            ctx.closure_container.clear();
        }
        ctx.capture_order = capture_order;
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
        self.validate_parent_hook_scope(&ctx, t[body].body(), None)?;
        if !closure {
            if ctx.final_function && visibility == "private" && label != "__construct" {
                self.private_final_method_warning(&ctx, ctx.declaration_line.unwrap_or(1))?;
            }
            self.signature_notices(&ctx,&t[..left],t[left].body(),label)?;
        }
        self.validate_literal_defaults(&ctx, t[left].body())?;
        ctx.deprecated = deprecation::declaration(&attributes,&ctx);
        let result_contract = call_types::ResultContract::read(&t[left + 1..body]);
        if let Some(contract @ (call_types::ResultContract::Void | call_types::ResultContract::Never)) = &result_contract {
            if let Some((line, message)) = call_types::invalid_return(contract, t[body].body()) {
                self.composition_error(&ctx, line, message.into())?;
            }
        }
        Ok(Rc::new(Function {
            contract: super::contracts::Prototype::read(t, left, body, closure || ctx.class.is_empty()),
            ctx,
            attributes: attributes.into(),
            typed: seek(&t[left + 1..body], ":").is_ok(),
            result_contract: result_contract.map(Rc::new),
            params: t[left].body_code().into(),
            body: Body::new(t[body].body_code()),
            captures,
            visibility,
        }))
    }
    pub(super) fn declare(&mut self, f: &Frame, h: &Tokens, body: &T, modifier_tokens: &Tokens) -> R<()> {
        self.composing_class(f, h, body, modifier_tokens)
    }
    pub(super) fn declare_linked_class(
        &mut self, f: &Frame, h: &Tokens, body: &T, modifier_tokens: &Tokens,
        ancestors: super::unit_linking::Ancestors,
    ) -> R<()> {
        let t = body.body();
        let class = qualify(&f.ctx.ns, at(h, 1)?.s());
        if self.known(&class) {
            return Err(format!("duplicate class {class}"));
        }
        let id = class.to_ascii_lowercase();
        let mut composition=super::contracts::Composition::default();
        if self.classes.contains_key(&id) {
            return Err(format!("duplicate class {class}"));
        }
        let mut c = Class {
            kind: s(h, 0).into(),
            declared: class.clone(),
            is_abstract: seek(modifier_tokens, "abstract").is_ok(),
            readonly_class: seek(modifier_tokens, "readonly").is_ok(),
            allow_dynamic: property_access::allows_dynamic(modifier_tokens,&f.ctx),
            origin: h[0].source_line().zip(self.call_trace.block_end(&f.ctx, body.pos))
                .map(|(start, end)| (f.ctx.file.clone(), start, end)),
            doc_comment: modifier_tokens.iter().chain(h.first()).filter_map(|token|
                self.call_trace.doc_comment(&f.ctx, token.pos)).last(),
            ..Default::default()
        };
        let mut env = Frame {
            ctx: f.ctx.clone(),
            ..Default::default()
        };
        env.ctx.method.clear();
        env.ctx.function.clear();
        env.ctx.class = class.clone();
        env.ctx.called = class;
        if c.kind == "enum" {
            super::enums::declare_metadata(&mut c, (s(h, 2) == ":").then(|| s(h, 3)))?;
        }
        c.base = ancestors.base;
        c.interfaces.extend(ancestors.interfaces);
        for interface in &c.interfaces {
            if let Some(base) = self.classes.get(&interface.to_ascii_lowercase()) {
                for name in &base.constant_order {
                    let value = &base.constants[name];
                    env.declared_constants.insert(name.clone(), value.share());
                    if c.constants.insert(name.clone(), value.share()).is_none() {
                        c.constant_order.push(name.clone());
                    }
                }
                c.constant_declarations.extend(base.constant_declarations.clone());
            }
        }
        // A declaration-time constant can use an earlier case without a
        // published class. Materialize that enum while composing its members.
        let immediate_cases = c.kind == "enum" && t.iter().any(|token| token.s() == "const");
        let mut declared_methods = HashSet::new();
        let mut trait_adaptations = Vec::new();
        let mut i = 0;
        while i < t.len() {
            let a = &t[i..];
            if s(a, 0) == ";" {
                i += 1;
                continue;
            }
            let n = a
                .iter()
                .enumerate()
                .position(|(index, token)| {
                    token.s() == ";" || token.s() == "{"
                        && !matches!(s(a, index.wrapping_sub(1)), "::" | "->" | "?->")
                })
                .ok_or("unterminated class member")?;
            let member = &a[..n];
            let attributes_end = member.iter().take_while(|token| token.s() == "[").count();
            let case_tokens = &member[attributes_end..];
            if c.kind == "enum" && s(case_tokens, 0) == "case" {
                let name = at(case_tokens, 1)?.s();
                if c.constants.contains_key(name) {
                    let origin = composition.traits.iter().find_map(|trait_name| {
                        self.classes.get(trait_name).filter(|decl| decl.constants.contains_key(name))
                    });
                    if let Some(origin) = origin {
                        let class = &c.declared;
                        let trait_name = &origin.declared;
                        let line = h[0].source_line().unwrap_or(1);
                        return self.composition_error(&env.ctx, line, format!(
                            "Cannot use trait {trait_name}, because {trait_name}::{name} conflicts with enum case {class}::{name}"
                        ));
                    }
                    return Err("duplicate case".into());
                }
                if let Some(attrs) = super::reflection_attributes::Declaration::read(&member[..attributes_end], &env.ctx) {
                    c.constant_attributes.insert(name.into(), attrs);
                }
                let member = case_tokens;
                let mut backing = V::Null;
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
                    backing = value;
                } else if member.len() != 2 {
                    return Err("unexpected enum value".into());
                }
                if immediate_cases {
                    let case = self.allocate_enum_case(&c.declared, name, &backing)?;
                    env.declared_constants.insert(name.into(), case.share());
                    c.constants.insert(name.into(), case);
                }
                c.register_enum_case(name, backing);
            } else if let Ok(j) = seek(&member[..seek(member, "=").unwrap_or(n)], "function") {
                let name =
                    s(member, j + 1 + usize::from(s(member, j + 1) == "&")).to_ascii_lowercase();
                if !c.method_order.contains(&name) {
                    c.method_order.push(name.clone());
                }
                if a[n].s() == "{" {
                    let fun = self.function(&env, &a[..=n], false)?;
                    composition.methods.push(name.clone());
                    if name == "__construct" {
                        self.declare_promoted_properties(&mut c, &env.ctx, &fun.params)?;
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
                if a[n].s() == "{" {
                    trait_adaptations.extend(trait_methods::adaptations(&env.ctx, a[n].body())?);
                }
                for name in parts(&member[1..]) {
                    let name = env.ctx.resolve(&spelling(name));
                    self.ensure(&name)?;
                    composition.traits.push(name.to_ascii_lowercase());
                    let base = self
                        .classes
                        .get(&name.to_ascii_lowercase())
                        .ok_or("trait")?;
                    c.constant_attributes.extend(base.constant_attributes.clone());
                    for (name, comment) in &base.member_comments {
                        c.member_comments.entry(name.clone()).or_insert_with(|| comment.clone());
                    }
                    for k in &base.constant_order {
                        if c.enum_values.contains_key(k) {
                            let class = &c.declared;
                            let trait_name = &base.declared;
                            let line = h[0].source_line().unwrap_or(1);
                            return self.composition_error(&env.ctx, line, format!(
                                "Cannot use trait {trait_name}, because {trait_name}::{k} conflicts with enum case {class}::{k}"
                            ));
                        }
                        let v = &base.constants[k];
                        if !c.modifiers.contains_key(k) {
                            if c.constants.insert(k.clone(), v.share()).is_none() {
                                c.constant_order.push(k.clone());
                            }
                            if let Some(item) = base.constant_declarations.get(k) {
                                c.constant_declarations.insert(k.clone(), item.clone());
                            }
                            if let Some(&visibility) = base.constant_access.get(k) {
                                c.constant_access.insert(k.clone(), visibility);
                            }
                        }
                        env.declared_constants.insert(k.clone(), v.share());
                    }
                }
            } else {
                let head = &member[..seek(member, "=").unwrap_or(n)];
                let member_end = n;
                let doc_comment = head.iter().filter_map(|token|
                    self.call_trace.doc_comment(&env.ctx, token.pos)).last();
                for member in parts(member) {
                    let n = member.len();
                    let eq = seek(member, "=").unwrap_or(n);
                    let name = at(member, eq.checked_sub(1).ok_or("field")?)?.s();
                    let field_default = eq < n && name.starts_with('$') && seek(head, "static").is_err()
                        && super::field_defaults::needs_link(&member[eq + 1..]);
                    let value = match seek(head, "const") {
                        Ok(index) if index + 2 < head.len() => {
                            if eq == n { return Err("missing typed class constant initializer".into()); }
                            self.typed_constant_value(
                                &mut env, &mut c, name, &head[index + 1..head.len() - 1], &member[eq + 1..]
                            )?
                        }
                        Ok(_) if c.kind == "class" && eq < n
                            && super::field_defaults::needs_link(&member[eq + 1..]) => {
                            c.constant_declarations.insert(name.into(),
                                super::class_constants::Declaration::deferred(&env.ctx, &member[eq + 1..]));
                            V::Undefined
                        }
                        _ if field_default => V::Undefined,
                        _ if eq < n => self.eval(&mut env, &member[eq + 1..])?,
                        _ => V::Null,
                    };
                    if let Some(comment) = &doc_comment {
                        c.member_comments.insert(name.to_owned(), comment.clone());
                    } else {
                        c.member_comments.remove(name);
                    }
                    if seek(head, "const").is_ok() {
                        let modifiers = super::contracts::Modifiers::read(head);
                        c.constant_access.insert(name.into(), modifiers.visibility());
                        c.modifiers.insert(name.into(), modifiers);
                        c.constant_attributes.remove(name);
                        if let Some(attrs) = super::reflection_attributes::Declaration::read(head, &env.ctx) {
                            c.constant_attributes.insert(name.into(), attrs);
                        }
                        if !matches!(value, V::Undefined) {
                            env.declared_constants.insert(name.into(), value.share());
                        }
                        if c.constants.insert(name.into(), value).is_none() {
                            c.constant_order.push(name.into());
                        }
                    } else if let Some(k) = name.strip_prefix('$') {
                        let vis = property_access::read_visibility(head).unwrap_or("public");
                        if let Some(setter) = property_access::explicit_setter(head) {
                            c.set_visibility.insert(k.into(), setter);
                        }
                        c.visibility.insert(k.into(), vis.into());
                        c.property_order.push(k.into());
                        c.property_attributes.remove(k);
                        if let Some(attrs) = super::reflection_attributes::Declaration::read(head, &env.ctx) {
                            c.property_attributes.insert(k.into(), attrs);
                        }
                        if c.readonly_class || seek(head, "readonly").is_ok() {
                            c.hook_contract.readonly.insert(k.into());
                        }
                        if seek(head, "static").is_err() {
                            super::declarations::record_field_type(&mut c, &env.ctx, head, k, eq < n);
                            if field_default {
                                c.field_defaults.insert(k.into(), super::field_defaults::FieldDefault::new(&env.ctx, &member[eq + 1..]));
                            }
                        }
                        if a[member_end].s() == "{"
                            && !self.declare_hooks(&mut c, &env.ctx, k, a[member_end].body(), eq < n)?
                        {
                            continue;
                        }
                        let mut value = super::declarations::default_value(head, value);
                        let fields = if seek(head, "static").is_ok() {
                            value = self.record_static_contract(&mut c, &env.ctx, head, k, eq < n, value)?;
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
        self.compose_trait_methods(&mut c, &env.ctx, &mut composition, &trait_adaptations, &h[0])?;
        self.compose_trait_properties(&mut c, &env.ctx, &composition.traits, &h[0])?;
        if c.kind != "trait"
            && (c.methods.contains_key("__tostring") || c.signatures.contains_key("__tostring"))
            && !c.interfaces.iter().any(|name| self.is_a(name, "Stringable"))
            && (c.base.is_empty() || !self.is_a(&c.base, "Stringable"))
        {
            c.interfaces.push("Stringable".into());
        }
        self.check_hooks(&env.ctx, &mut c, &h[0])?;
        self.check_composition(&env.ctx,&mut c,composition,&h[0])?;
        self.check_legacy_serializable(&env.ctx, &c, &h[0])?;
        let name = c.declared.clone();
        let kind = c.kind.clone();
        if self.classes.insert(id, c).is_some() {
            return Err("recursive class declaration".into());
        }
        self.declared_types.push((name, kind));
        Ok(())
    }
    pub(super) fn known(&self, name: &str) -> bool {
        self.known_id(&name.to_ascii_lowercase())
    }
    fn known_id(&self, id: &str) -> bool {
        self.aliases.contains_key(id)
            || self.classes.contains_key(id)
            || super::introspection::builtin_class_kind(id).is_some()
    }
    pub(super) fn autoload(&mut self, name: &str) -> R<()> {
        let id = name.to_ascii_lowercase();
        if self.known_id(&id) || !self.autoloading.insert(id.clone()) {
            return Ok(());
        }
        let calls: Vec<_> = self.stack.iter().map(V::share).collect();
        let result = (|| {
            for callback in calls {
                self.invoke(&callback, vec![text(name)?])?;
                if self.known(name) { break; }
            }
            Ok(())
        })();
        self.autoloading.remove(&id);
        result
    }
    pub(super) fn ensure(&mut self, name: &str) -> R<()> {
        self.ensure_declared(name, "Class")
    }

    pub(super) fn ensure_interface(&mut self, name: &str) -> R<()> {
        self.ensure_declared(name, "Interface")
    }

    fn ensure_declared(&mut self, name: &str, kind: &str) -> R<()> {
        if name.eq_ignore_ascii_case("PropertyHookType") {
            return self.ensure_property_hook_enum();
        }
        if self.known(name) {
            return Ok(());
        }
        if self.is_composing_class(name) {
            return self.raise_error(format!("{kind} \"{name}\" not found"));
        }
        if self.link_pending_class(name)? {
            return Ok(());
        }
        self.autoload(name)?;
        if !self.known(name) {
            return self.raise_error(format!("{kind} \"{name}\" not found"));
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
            .then(|| self.aliases.get(lookup_key(name).as_ref()))
            .flatten();
        let name = target.map_or(name, String::as_str);
        if class.eq_ignore_ascii_case(name) {
            return true;
        }
        let walk = || {
            let key = lookup_key(class);
            let no_declared_parents = self.classes.get(key.as_ref())
                .is_none_or(|decl| decl.base.is_empty() && decl.interfaces.is_empty());
            if no_declared_parents
                && super::introspection::builtin_parents(&key).is_empty()
                && super::super::exceptions::ThrowableClass::named(key.as_bytes()).is_none()
            {
                return false;
            }
            let mut queue = vec![class];
            let mut visited = HashSet::new();
            while let Some(x) = queue.pop() {
                if x.eq_ignore_ascii_case(name) {
                    return true;
                }
                let key = lookup_key(x);
                if !visited.insert(key.clone()) {
                    continue;
                }
                if let Some(throwable) = super::super::exceptions::ThrowableClass::named(key.as_bytes()) {
                    queue.push(throwable.parent().map_or("Throwable", super::super::exceptions::ThrowableClass::name));
                }
                queue.extend(super::introspection::builtin_parents(&key).iter().copied());
                if let Some(c) = self.classes.get(key.as_ref()) {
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
    pub(super) fn lexical_private_method(&self, context: &Context, class: &str, name: &str) -> Option<Rc<Function>> {
        if context.class.is_empty() || class.eq_ignore_ascii_case(&context.class) {
            return None;
        }
        let owner = self.classes.get(lookup_key(&context.class).as_ref())?;
        let function = owner.methods.get(lookup_key(name).as_ref())?;
        if function.visibility == "private" && !function.ctx.static_function && self.is_a(class, &owner.declared) {
            Some(function.clone())
        } else {
            None
        }
    }

    pub(super) fn method(&self, name: &str, method: &str) -> Option<Rc<Function>> {
        self.method_by_id(lookup_key(name).as_ref(), method)
    }
    fn method_by_id(&self, id: &str, method: &str) -> Option<Rc<Function>> {
        let mut c = self.classes.get(id)?;
        let method = lookup_key(method);
        loop {
            if let Some(r) = c.methods.get(method.as_ref()) {
                return Some(r.clone());
            }
            if c.base.is_empty() {
                return None;
            }
            c = self.classes.get(lookup_key(&c.base).as_ref())?;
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
    pub(super) fn instantiation_error(&self, name: &str) -> Option<String> {
        let declaration = self.lookup_declared_type(name)?;
        let kind = match declaration.kind.as_str() {
            "trait" => "trait",
            "interface" => "interface",
            "enum" => "enum",
            "class" if declaration.is_abstract => "abstract class",
            _ => return None,
        };
        Some(format!("Cannot instantiate {kind} {}", declaration.declared))
    }

    pub(super) fn init_fields(&mut self, obj: ObjectId, name: &str) -> R<()> {
        self.initialize_field_defaults(name)?;
        self.copy_instance_fields(obj, name)
    }

    fn copy_instance_fields(&mut self, obj: ObjectId, name: &str) -> R<()> {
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
                let v = if c.no_field_default.contains(k) && c.field_types.contains_key(k) {
                    &V::Undefined
                } else {
                    &c.fields[k]
                };
                self.heap
                    .set_property(obj, &bytes(k)?, v)
                    .map_err(|_| "field limit")?
            }
        }
        Ok(())
    }
    pub(super) fn new_object(&mut self, name: &str, args: Vec<V>) -> R<V> {
        self.new_object_bound(name,args.into())
    }
    pub(super) fn new_object_bound(&mut self, name: &str, arguments: call_arguments::Arguments) -> R<V> {
        self.new_object_evaluating(name, |_| Ok(arguments))
    }

    pub(super) fn new_object_evaluating(
        &mut self, name: &str, evaluate: impl FnOnce(&mut Self) -> R<call_arguments::Arguments>,
    ) -> R<V> {
        self.ensure(name)?;
        if name.eq_ignore_ascii_case("Deprecated") {
            let call_arguments::Arguments { values: args, named } = evaluate(self)?;
            let (frame,_) = self.call_trace.diagnostic_origin();
            let values = args.into_iter().map(|value| (None, value))
                .chain(named.into_iter().map(|(name, value)| (Some(name), value))).collect();
            return self.deprecated_object(values,&frame.ctx);
        }
        let alias = self.aliases.get(&name.to_ascii_lowercase()).cloned();
        let name = alias.as_deref().unwrap_or(name);
        let name = super::introspection::builtin_class_spelling(name).unwrap_or(name);
        if let Some(message) = self.instantiation_error(name) {
            return self.raise_error(message);
        }
        self.initialize_class_constants(name)?;
        if matches!(
            name.to_ascii_lowercase().as_str(),
            "datetimeinterface" | "dateperiod" | "dateinterval"
        ) {
            return Err("native date construction unsupported".into());
        }
        // Resolve deferred defaults before reserving an object identity. An
        // autoloader can instantiate this class while resolution is in flight.
        self.initialize_field_defaults(name)?;
        let obj = self.heap.object().map_err(|_| "object limit")?;
        let arguments = if self.tracks_scoped_roots() {
            self.with_allocation_root(obj, evaluate)?
        } else {
            evaluate(self)?
        };
        self.objects.insert(obj, name.into());
        self.initialize_new_object(obj, name, arguments)
    }

    fn initialize_new_object(
        &mut self, obj: ObjectId, name: &str, arguments: call_arguments::Arguments,
    ) -> R<V> {
        let call_arguments::Arguments { values: args, named } = arguments;
        if name.eq_ignore_ascii_case("Fiber") {
            return self.fiber_object(obj, &args);
        }
        if name.eq_ignore_ascii_case("SensitiveParameterValue") {
            return self.wrap_sensitive(obj, args.first().ok_or("sensitive parameter value is required")?);
        }
        if name.eq_ignore_ascii_case("WeakReference") {
            return self.reject_weak_reference_constructor(obj);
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
            self.object_maps.insert(obj, object_map_store::Store::default());
            return Ok(V::Object(obj));
        }
        if name.eq_ignore_ascii_case("ArrayIterator") && matches!(args.first(), Some(V::Object(_))) {
            self.init_object_iterator(obj, &args)?;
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
        if name.eq_ignore_ascii_case("ReflectionClassConstant") {
            return self.reflect_class_constant(obj, &args);
        }
        if name.eq_ignore_ascii_case("Attribute") {
            return self.construct_attribute_marker(obj, &args);
        }
        if name.eq_ignore_ascii_case("ReflectionProperty") {
            let subject = args.first().ok_or("class name")?;
            let class = self.object_class(subject)?;
            self.ensure(&class)?;
            let key = string(args.get(1).ok_or("property name")?)?;
            let mut owner = class.clone();
            while let Some(decl) = self.classes.get(&owner.to_ascii_lowercase()) {
                if decl.property_order.contains(&key) {
                    break;
                }
                owner = decl.base.clone()
            }
            if owner.is_empty() || !self.classes.contains_key(&owner.to_ascii_lowercase()) {
                if let V::Object(subject) = subject {
                    let subject = self.lazy_instance(*subject);
                    if self.heap.property(subject, key.as_bytes()).map_err(|_| "reflection dynamic property")?.is_some() {
                        owner = class;
                    }
                }
            }
            if !self.classes.contains_key(&owner.to_ascii_lowercase())
                && !(matches!(subject, V::Object(id) if self.heap.property(self.lazy_instance(*id), key.as_bytes()).is_ok_and(|value| value.is_some())))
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
            let member = args.first().ok_or("method class")?;
            let class = self.object_class(member)?;
            self.ensure(&class)?;
            let key = string(args.get(1).ok_or("method name")?)?;
            if let V::Object(id) = member {
                if key.eq_ignore_ascii_case("__invoke") {
                    if let Some((_, function)) = self.named_callbacks.get(id).cloned() {
                        return self.reflect_native(obj, function, Some(("Closure", "__invoke")));
                    }
                }
            }
            if class.eq_ignore_ascii_case("DateTime") && key.eq_ignore_ascii_case("__construct")
                && self.lookup_declared_type(&class).is_none()
            {
                return self.reflect_native(obj, "__construct".into(), Some(("DateTime", "__construct")));
            }
            if let Some(canonical) = self.enum_method_name(&class, &key) {
                return self.reflect_enum_method(obj, &class, canonical);
            }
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
            for (k, v) in [("name", fun.ctx.exposed_function_name()), ("class", &fun.ctx.class)] {
                self.heap
                    .set_property(obj, &bytes(k)?, &text(v)?)
                    .map_err(|_| "reflection method")?;
            }
            self.reflections.insert(obj, fun);
            return Ok(V::Object(obj));
        }
        if ["ReflectionClass", "ReflectionObject", "ReflectionEnum"].iter().any(|kind| name.eq_ignore_ascii_case(kind)) {
            let subject = self.object_class(args.first().ok_or("reflection argument")?)?;
            self.ensure(&subject)?;
            if name.eq_ignore_ascii_case("ReflectionEnum") && !self.is_a(&subject, "UnitEnum") {
                return self.native_exception("ReflectionException", format!("Class {subject} is not an enum"));
            }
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
            let fun = match args.first() {
                Some(V::Object(o)) => {
                    if let Some((_, function)) = self.named_callbacks.get(o).cloned() {
                        return self.reflect_native(obj, function, None);
                    }
                    self.closures.get(o).ok_or("not a closure")?.clone()
                }
                Some(value) => {
                    let name = string(value)?;
                    let key = name.trim_start_matches('\\').to_ascii_lowercase();
                    if let Some(function) = self.functions.get(&key) {
                        function.clone()
                    } else if self.has_function(&key) {
                        return self.reflect_native(obj, key, None);
                    } else {
                        return self.native_exception("ReflectionException", format!("Function {name}() does not exist"));
                    }
                }
                None => return Err("reflection needs closure or function name".into()),
            };
            self.heap
                .set_property(obj, &bytes("name")?, &text(&super::closure_debug::reflection_function_name(&fun.ctx))?)
                .map_err(|_| "reflection name")?;
            self.reflections.insert(obj, fun);
            return Ok(V::Object(obj));
        }
        self.construct_bound_instance(obj, name, call_arguments::Arguments { values: args, named })
    }

    pub(super) fn construct_instance(&mut self, obj: ObjectId, name: &str, args: Vec<V>) -> R<V> {
        self.initialize_field_defaults(name)?;
        self.construct_bound_instance(obj,name,args.into())
    }
    fn construct_bound_instance(&mut self, obj: ObjectId, name: &str, arguments: call_arguments::Arguments) -> R<V> {
        let call_arguments::Arguments { values: args, named } = arguments;
        self.copy_instance_fields(obj, name)?;
        if self.is_a(name, "ArrayObject") {
            if self.method(name, "__construct").is_none() {
                self.init_array_object(obj, &args)?;
                return Ok(V::Object(obj));
            }
            self.init_array_object(obj, &[])?;
        }
        let throwable = self.is_a(name, "Throwable");
        if throwable {
            self.call_trace.note(obj);
        }
        if let Some(fun) = self.method(name, "__construct") {
            self.call_bound(fun, name, Some(obj), call_arguments::Arguments { values: args, named }, false)?;
        } else if throwable {
            self.throwable_init(obj, name, call_arguments::Arguments { values: args, named })?;
        } else if self.is_a(name, "DateTimeZone") {
            self.zone_call(obj, "__construct", &args)?;
        } else if self.is_a(name, "DateTimeInterface") {
            self.date_call(obj, "__construct", &args)?;
        } else if self.is_a(name, "MultipleIterator") {
            self.construct_multiple_iterator(obj, call_arguments::Arguments { values: args, named })?;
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
        self.call_result(fun, class, obj, args, false)
    }
    pub(super) fn call_result(
        &mut self,
        fun: Rc<Function>,
        class: &str,
        obj: Option<ObjectId>,
        args: Vec<V>,
        capture_return_reference: bool,
    ) -> R<V> {
        self.call_bound(fun,class,obj,args.into(),capture_return_reference)
    }

    pub(super) fn call_bound(
        &mut self, fun: Rc<Function>, class: &str, obj: Option<ObjectId>,
        arguments: call_arguments::Arguments, capture_return_reference: bool,
    ) -> R<V> {
        self.call_bound_in_scope(fun, class, obj, arguments, capture_return_reference, None)
    }

    pub(super) fn call_rooted_function(
        &mut self, caller: &Frame, function: Rc<Function>, arguments: call_arguments::Arguments,
        capture_return_reference: bool,
    ) -> R<V> {
        self.call_bound_in_scope(function, "", None, arguments, capture_return_reference, Some(caller))
    }

    fn call_bound_in_scope(
        &mut self, fun: Rc<Function>, class: &str, obj: Option<ObjectId>,
        arguments: call_arguments::Arguments, capture_return_reference: bool, caller: Option<&Frame>,
    ) -> R<V> {
        self.deprecate_callable(&fun.ctx,None)?;
        if (obj.is_some() || !fun.captures.is_empty()) && caller.is_none() && !capture_return_reference
            && self.try_integer_reference_update(&fun, &arguments)
        {
            return Ok(V::Null);
        }
        let args: Rc<[V]> = arguments.values.into();
        let trace_args = self.trace_arguments(&fun, &args)?;
        let named_trace = self.trace_named_arguments(&fun,&arguments.named)?;
        self.call_trace.enter_named(&fun.ctx, obj, trace_args,named_trace)?;
        let caller_site = self.call_trace.site;
        let result = self.call_frame(fun, class, obj, args, &arguments.named, capture_return_reference, caller);
        self.call_trace.site = caller_site;
        self.call_trace.leave();
        result
    }

    fn call_frame(
        &mut self, fun: Rc<Function>, class: &str, obj: Option<ObjectId>,
        args: Rc<[V]>, named: &[(String,V)], capture_return_reference: bool, caller: Option<&Frame>,
    ) -> R<V> {
        let mut f = self.prepare_call_frame(&fun, class, obj, args, named, capture_return_reference)?;
        let returned = if fun.body.is_generator() {
            return self.generator(f, fun.body.code.clone());
        } else {
            let flow = if let Some(caller) = caller {
                self.function_body_with_parent(&mut f, &fun.body.code, caller)
            } else {
                self.block(&mut f, &fun.body.code)
            }?;
            match flow {
                Flow::Next => None,
                Flow::Return(value) => Some(value),
                _ => return Err("function flow".into()),
            }
        };
        if let Some(contract) = fun.result_contract.as_deref() {
            self.check_result(&f.ctx,contract,returned)
        } else {
            Ok(returned.unwrap_or(V::Null))
        }
    }
    pub(super) fn prepare_call_frame(
        &mut self, fun: &Function, class: &str, obj: Option<ObjectId>,
        args: Rc<[V]>, named: &[(String,V)], capture_return_reference: bool,
    ) -> R<Frame> {
        let slots = fun.params.slots();
        let capacity = fun.captures.len() + slots.len() + usize::from(obj.is_some());
        let mut f = Frame::for_call(fun.ctx.clone(), args, capture_return_reference, capacity);
        f.parameters = Some(fun.params.clone());
        if !class.is_empty() && f.ctx.called != class {
            f.ctx.called = class.into()
        }
        for (k, v) in &fun.captures {
            f.vars.insert(k.clone(), v.share());
        }
        if let Some(o) = obj {
            f.vars.insert("$this".into(), V::Object(o));
        }
        let strict = self.call_trace.caller_strict();
        for (i, slot) in slots.iter().enumerate() {
            let n = fun.params[slot.name.ok_or("parameter name")?].s();
            let checked = |request: &mut Self, value: V, index| {
                if let Some(contract) = &slot.contract {
                    let label = if slot.variadic { "" } else { n };
                    request.check_parameter(&f, contract, label, index, value, strict)
                } else {
                    Ok(value)
                }
            };
            let v = if slot.variadic {
                let mut rest = self.array();
                for (index, value) in f.args.iter().enumerate().skip(i) {
                    rest.append(checked(self, value.share(), index)?).map_err(|_| "variadic parameter limit")?;
                }
                for (offset, (name,value)) in named.iter().enumerate() {
                    let index = f.args.len().max(i) + offset;
                    let value = checked(self,value.share(),index)?;
                    rest.set(Key::bytes(name.as_bytes()),value).map_err(|_| "named variadic parameter limit")?;
                }
                V::Array(rest)
            } else if let Some(v) = f.args.get(i).filter(|v| !matches!(v, V::Undefined)) {
                let value = if !slot.by_reference && matches!(v, V::Reference(_)) {
                    self.heap.dereference(v).map_err(|_| "argument reference")?.share()
                } else {
                    v.share()
                };
                checked(self, value, i)?
            } else if let Some(default) = &slot.default {
                let value = self.eval_constant_initializer(&mut f, &fun.params[default.clone()])?;
                if slot.widen_float { super::declarations::widen(value) } else { value }
            } else {
                if matches!(f.args.get(i), Some(V::Undefined)) {
                    let callable = self.call_trace.callable_display_name(&f.ctx);
                    return self.native_exception("ArgumentCountError", format!("{callable}(): Argument #{} ({n}) not passed", i + 1));
                }
                let required = slots.iter().rposition(|slot| !slot.variadic && slot.default.is_none()).map_or(0, |index| index + 1);
                return self.missing_parameter(&f.ctx, f.args.len(), required, slots.len());
            };
            if slot.promoted {
                let object = obj.ok_or("promoted parameter without instance")?;
                self.initialize_promoted_property(&f, object, n.trim_start_matches('$'), &v)?;
            }
            f.vars.insert(n.into(), v);
        }
        if f.args.iter().any(|value| matches!(value,V::Undefined)) {
            let mut supplied = Vec::with_capacity(f.args.len());
            for (index,value) in f.args.iter().enumerate() {
                if matches!(value,V::Undefined) {
                    let name = slots.get(index).and_then(|slot|slot.name).map_or("",|name|fun.params[name].s());
                    supplied.push(f.vars.snapshot(name));
                } else {
                    supplied.push(value.share());
                }
            }
            f.args = supplied.into();
        }
        Ok(f)
    }
    pub(super) fn dispatch(
        &mut self,
        caller: &Frame,
        target: &V,
        name: &str,
        args: Vec<V>,
    ) -> R<V> {
        self.dispatch_scope(caller, target, name, args, false, None, None, None, false)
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
        line: Option<u32>,
        capture_return_reference: bool,
    ) -> R<V> {
        self.dispatch_bound(caller,target,name,args.into(),forward_scope,site,predicted,line,capture_return_reference)
    }
    pub(super) fn dispatch_bound(
        &mut self, caller: &Frame, target: &V, name: &str, arguments: call_arguments::Arguments,
        forward_scope: bool, site: Option<u32>, predicted: Option<Rc<predictor::Target>>,
        line: Option<u32>, capture_return_reference: bool,
    ) -> R<V> {
        let call_arguments::Arguments { values: args, named } = arguments;
        // Keep native dispatch, scope and visibility checks on every call.
        // A positive prediction can only come from a published ordinary class.
        let predicted = predicted.as_deref().filter(|p| {
            matches!(target, V::Object(id) if self.objects.get(id) == Some(&p.class))
        });
        let fallback;
        let class = if let Some(hit) = predicted {
            &hit.class
        } else {
            if !matches!(target, V::Object(_) | V::Bytes(_)) {
                let kind = self.value_type(target)?;
                return self.raise_error(format!("Call to a member function {name}() on {kind}"));
            }
            fallback = self.object_class(target)?;
            &fallback
        };
        if name.eq_ignore_ascii_case("__construct") && self.is_a(&class, "Throwable")
            && self.method(&class, name).is_none()
        {
            let object = match target {
                V::Object(id) => Some(*id),
                _ => match caller.vars.get("$this") {
                    Some(V::Object(id)) if self.is_a(&caller.ctx.class, &class) => Some(*id),
                    _ => None,
                },
            };
            if let Some(id) = object {
                let actual = self.object_class(&V::Object(id))?;
                self.throwable_init(id, &actual, call_arguments::Arguments { values: args, named })?;
                return Ok(V::Null);
            }
        }
        if let V::Object(id) = target {
            if self.multiple_iterators.contains_key(id) && self.method(class, name).is_none() {
                return self.multiple_iterator_call(caller, *id, name, args);
            }
        }
        if class.eq_ignore_ascii_case("Fiber") && !self.classes.contains_key("fiber") {
            match target {
                V::Object(id) if !matches!(name.to_ascii_lowercase().as_str(), "getcurrent" | "suspend") => return self.fiber_method(*id, name, args),
                _ => return self.fiber_static(name),
            }
        }
        let class_id = predicted.is_none().then(|| lookup_key(class));
        let declared = class_id.as_deref().and_then(|id| self.classes.get(id));
        let ordinary = declared.is_some_and(|c| c.kind == "class");
        let known_decl = declared.is_some();
        if declared.is_some_and(|c| c.kind == "enum") {
            if let Some(method) = self.enum_method_name(class, name) {
                return self.call_enum_native(caller, class, method, &args);
            }
        }
        if class.eq_ignore_ascii_case("WeakReference") {
            if name.eq_ignore_ascii_case("create") {
                let Some(value) = args.first() else {
                    return self.native_exception("ArgumentCountError", "WeakReference::create() expects exactly 1 argument, 0 given".into());
                };
                let V::Object(id) = value else {
                    let kind = self.value_type(value)?;
                    return self.native_exception("TypeError", format!("WeakReference::create(): Argument #1 ($object) must be of type object, {kind} given"));
                };
                if self.resource(value).is_some() {
                    return self.native_exception("TypeError", "WeakReference::create(): Argument #1 ($object) must be of type object, resource given".into());
                }
                if let Some((r, _)) = self.weak_refs.iter().find(|(_, v)| *v == id) {
                    return Ok(V::Object(*r));
                }
                let r = self.reflect("WeakReference", &[])?;
                self.weak_refs.insert(r, *id);
                return Ok(V::Object(r));
            }
            if name.eq_ignore_ascii_case("get") {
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
            if class.eq_ignore_ascii_case("SensitiveParameterValue") {
                return self.sensitive_method(*o, name);
            }
            if self.object_maps.contains_key(o) {
                return self.call_object_map(*o, class, name, &args);
            }
            if matches!(name, "getTrace" | "getTraceAsString" | "getLine" | "getFile" | "getCode" | "getPrevious" | "getSeverity" | "__toString")
                && self.is_a(&class, "Throwable") && self.method(&class, name).is_none()
            {
                if let Some(result) = self.throwable_detail(*o, name) {
                    return result;
                }
            }
            if name == "getMessage" && self.is_a(&class, "Throwable") {
                return self.native_throwable_message(*o, caller);
            }
            if class == "ReflectionClassConstant" {
                return self.reflected_class_constant(*o, name, &args);
            }
            if class == "ReflectionAttribute" {
                return self.reflected_attribute(*o, name, &args);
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
                if name == "getDocComment" {
                    let owner = string(self.heap.property(*o, b"class").map_err(|_| "property owner")?
                        .ok_or("reflection property owner")?)?;
                    return self.reflected_member_comment(&owner, &format!("${key}"));
                }
                if name == "getAttributes" {
                    let owner = string(self.heap.property(*o, b"class").map_err(|_| "property owner")?
                        .ok_or("reflection property owner")?)?;
                    let attrs = self.classes.get(&owner.to_ascii_lowercase())
                        .and_then(|decl| decl.property_attributes.get(&key)).cloned();
                    return self.declaration_attributes(attrs.as_ref(), &args, super::reflection_attributes::PROPERTY);
                }
                if matches!(name, "getType" | "hasType") {
                    return self.reflection_property_type(*o, &key, name == "hasType");
                }
                if matches!(name, "getHook" | "hasHook" | "getHooks") {
                    return self.reflect_property_hooks(*o, &key, name, &args);
                }
                if let Some(result) = self.property_metadata(*o, &key, name) {
                    return result;
                }
                let Some(V::Object(receiver)) = args.first() else {
                    return Err("object for property".into());
                };
                let owner = string(self.heap.property(*o, b"class").map_err(|_| "reflection property owner")?.ok_or("reflection property owner")?)?;
                if let Some(result) = self.lazy_property_method(*receiver, &owner, &key, name, &args) {
                    return result;
                }
                if name == "setValue" {
                    let target = self.lazy_property_access(*receiver, &key)?;
                    let value = self.checked_field_value(target, &key, args.get(1).ok_or("property value")?.share())?;
                    self.heap
                        .set_property(target, &bytes(&key)?, &value)
                        .map_err(|_| "property write")?;
                    return Ok(V::Null);
                }
                if name == "getValue" {
                    let target = self.lazy_property_access(*receiver, &key)?;
                    return Ok(self
                        .heap
                        .property(target, key.as_bytes())
                        .map_err(|_| "property read")?
                        .map_or(V::Null, V::share));
                }
            }
            if self.has_object_iterator(*o) {
                if let Some(result) = self.object_iterator_method(*o, name, &args, caller, line) {
                    return result;
                }
            }
            if class == "Generator" || self.iterators.contains_key(o) {
                return self.iterator_method(*o, name, args);
            }
            if let Some(parameter) = self.native_parameters.get(o).copied() {
                return self.reflected_native_parameter(caller, parameter, name, line);
            }
            if let Some(info) = self.reflected_native.get(o).cloned() {
                return self.reflected_native_method(caller, info, name, args, named, line);
            }
            if let Some((fun, i)) = self.parameters.get(o).cloned() {
                return self.parameter(fun, i, name, &args, caller, line);
            }
            if let Some(hook) = self.reflected_hooks.get(o).cloned() {
                return self.reflected_hook_method(hook, name, args);
            }
            if class == "ReflectionMethod" && !self.reflections.contains_key(o) {
                if let Some(result) = self.reflected_enum_method(*o, name) {
                    return result;
                }
            }
            if self.reflected_types.contains_key(o) {
                return self.reflected_type_method(*o, name);
            }
            if let Some(subject) = self.reflected_classes.get(o) {
                if matches!(name, "newLazyGhost" | "newLazyProxy" | "resetAsLazyGhost" | "resetAsLazyProxy" | "initializeLazyObject" | "isUninitializedLazyObject" | "markLazyObjectAsInitialized" | "getLazyInitializer" | "newInstanceWithoutConstructor") {
                    let subject = subject.clone();
                    if let Some(result) = self.lazy_class_method(&subject, name, &args) {
                        return result;
                    }
                }
            }
            if let Some(subject) = self.reflected_classes.get(o) {
                let (ns, short) = subject.rsplit_once('\\').unwrap_or(("", subject.as_str()));
                return match name {
                    "newInstanceWithoutConstructor" => {
                        let Some(message) = self.instantiation_error(subject) else {
                            return Err("ReflectionClass::newInstanceWithoutConstructor unsupported".into());
                        };
                        self.reflected_instantiation_error(*o, name, args, message)
                    }
                    "getConstants" if self.is_a(subject, "UnitEnum") => {
                        let subject = subject.clone();
                        self.enum_constants(&subject)
                    }
                    "__toString" => {
                        let subject = subject.clone();
                        self.export_reflected_class(&subject)
                    }
                    "getInterfaceNames" | "getInterfaces" => {
                        let subject = subject.clone();
                        self.reflected_interfaces(&subject, name == "getInterfaces")
                    }
                    "getTraitAliases" => {
                        let mut aliases = self.array();
                        if let Some(class) = self.lookup_declared_type(subject) {
                            for (alias, origin) in &class.trait_aliases {
                                aliases.set(Key::bytes(alias.as_bytes()), text(origin)?)
                                    .map_err(|_| "trait alias list")?;
                            }
                        }
                        Ok(V::Array(aliases))
                    }
                    "getDefaultProperties" => self.reflected_default_properties(subject),
                    "getDocComment" => super::reflection::reflected_comment(
                        self.lookup_declared_type(subject).and_then(|class| class.doc_comment.as_deref()),
                    ),
                    "getConstant" | "hasConstant" => {
                        let subject = subject.clone();
                        let member = string(args.first().ok_or("reflection constant name")?)?;
                        self.reflection_read_constant(&subject, &member, name == "hasConstant")
                    }
                    "isInterface" | "isTrait" => {
                        let kind = if name == "isTrait" { "trait" } else { "interface" };
                        Ok(V::Bool(self.lookup_declared_type(subject).map(|class| class.kind.as_str())
                            .or_else(|| super::introspection::builtin_class_kind(subject)) == Some(kind)))
                    }
                    "isEnum" => Ok(V::Bool(self.is_a(subject, "UnitEnum"))),
                    "isBacked" if class == "ReflectionEnum" => Ok(V::Bool(self.is_a(subject, "BackedEnum"))),
                    "getBackingType" if class == "ReflectionEnum" => {
                        let ty = self.classes.get(&subject.to_ascii_lowercase()).and_then(|decl| decl.enum_backing.clone());
                        match ty {
                            Some(ty) => self.named_reflected_type(&ty, true, false),
                            None => Ok(V::Null),
                        }
                    }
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
                    "getAttributes" if subject.eq_ignore_ascii_case("Attribute") => {
                        self.attribute_marker_reflection(&args)
                    }
                    "getAttributes" => {
                        let attrs = self.lookup_declared_type(subject).and_then(|class| class.attributes.clone());
                        self.declaration_attributes(attrs.as_ref(), &args, super::reflection_attributes::CLASS)
                    }
                    "getReflectionConstant" => {
                        let class = text(subject)?;
                        let member = args.first().ok_or("reflection constant name")?.share();
                        match self.class_constant_owner(subject, &string(&member)?) {
                            Some(_) => self.new_object("ReflectionClassConstant", vec![class, member]),
                            None => Ok(V::Bool(false)),
                        }
                    }
                    "getMethod" | "getProperty" => {
                        let class = text(subject)?;
                        let member = args.first().ok_or("reflection member name")?.share();
                        let reflector = if name == "getMethod" { "ReflectionMethod" } else { "ReflectionProperty" };
                        self.new_object(reflector, vec![class, member])
                    }
                    "newInstance" | "newInstanceArgs" => {
                        let subject = subject.clone();
                        if let Some(message) = self.instantiation_error(&subject) {
                            return self.reflected_instantiation_error(*o, name, args, message);
                        }
                        self.reflected_new_instance(&subject, name, args, named)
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
                    "hasMethod" => {
                        let method = string(args.first().ok_or("method")?)?;
                         Ok(V::Bool(self.method(subject, &method).is_some() || self.enum_method_name(subject, &method).is_some()))
                    }
                    "getProperties" => {
                        let subject = subject.clone();
                        self.reflected_property_list(&subject, &args)
                    }
                    "hasProperty" => {
                        let name = string(args.first().ok_or("property name")?)?;
                        Ok(V::Bool(self.reflected_property_owner(subject, &name).is_some()))
                    }
                    _ => Err(format!("ReflectionClass::{name} unsupported")),
                };
            }
            if let Some(fun) = self.reflections.get(o).cloned() {
                if name == "__toString" {
                    return self.export_reflected_callable(&fun, &class);
                }
                if name == "getDocComment" {
                    return super::reflection::reflected_comment(fun.ctx.doc_comment.as_deref());
                }
                if name == "getAttributes" {
                    let target = if class == "ReflectionMethod" {
                        super::reflection_attributes::METHOD
                    } else {
                        super::reflection_attributes::FUNCTION
                    };
                    return self.attributes(&fun.attributes, &fun.ctx, &args, target);
                }
                if matches!(name, "invoke" | "invokeArgs") {
                    return self.reflected_invoke(fun, class == "ReflectionMethod", name, args, named);
                }
                if name == "getClosureThis" {
                    return Ok(lookup(&fun.captures, "$this"));
                }
                if name == "isAnonymous" {
                    return Ok(V::Bool(fun.ctx.function.ends_with("{closure}")));
                }
                match name {
                    "isFinal" if class == "ReflectionMethod" => return Ok(V::Bool(fun.ctx.final_function)),
                    "isPublic" if class == "ReflectionMethod" => return Ok(V::Bool(fun.visibility == "public")),
                    "isProtected" if class == "ReflectionMethod" => return Ok(V::Bool(fun.visibility == "protected")),
                    "isPrivate" if class == "ReflectionMethod" => return Ok(V::Bool(fun.visibility == "private")),
                    "getName" if class == "ReflectionFunction" => {
                        return text(&super::closure_debug::reflection_function_name(&fun.ctx));
                    }
                    "getName" => return text(fun.ctx.exposed_function_name()),
                    "getShortName" if class == "ReflectionFunction" => {
                        if fun.ctx.function.ends_with("{closure}") {
                            return text(&super::closure_debug::closure_name(&fun.ctx));
                        }
                        return text(fun.ctx.function.rsplit_once('\\').map_or(&fun.ctx.function, |(_, short)| short));
                    }
                    "getNamespaceName" | "inNamespace" if class == "ReflectionFunction" => {
                        let namespace = if fun.ctx.function.ends_with("{closure}") {
                            if fun.ctx.closure_container.is_empty() { fun.ctx.ns.as_str() } else { "" }
                        } else {
                            fun.ctx.function.rsplit_once('\\').map_or("", |(ns, _)| ns)
                        };
                        return if name == "getNamespaceName" { text(namespace) } else { Ok(V::Bool(!namespace.is_empty())) };
                    }
                    _ => {}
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
                if name == "getReturnType" {
                    return self.reflected_return_type(&fun);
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
        if class.eq_ignore_ascii_case("Closure") {
            if name.eq_ignore_ascii_case("call") && !named.is_empty() {
                let V::Object(id) = target else { return Err("Closure::call requires an object".into()) };
                return self.call_closure_bound(caller, *id, call_arguments::Arguments { values: args, named }, line);
            }
            if name.eq_ignore_ascii_case("__invoke") && !named.is_empty() {
                return self.invoke_bound(target,call_arguments::Arguments { values: args,named },capture_return_reference);
            }
            if let Some(result) = self.closure_dispatch(caller, target, name, args.as_slice(), line, capture_return_reference) {
                return result;
            }
        }
        if predicted.is_none() && !known_decl {
            self.ensure(&class)?;
        }
        let obj = if let V::Object(o) = target {
            Some(*o)
        } else {
            None
        };
        let lexical = obj.and_then(|_| self.lexical_private_method(&caller.ctx, class, name));
        let resolved = match (lexical, predicted) {
            (Some(function), _) => Some(function),
            (_, Some(entry)) => Some(entry.fun.clone()),
            (None, None) => {
                let fun = self.method_by_id(class_id.as_deref().ok_or("method class")?, name);
                if ordinary && obj.is_some() {
                    if let (Some(site), Some(fun)) = (site, &fun) {
                        self.learn_method(site, &class, name, fun);
                    }
                }
                fun
            }
        };
        if resolved.is_none() {
            if let Some(object) = obj.or_else(|| match caller.vars.get("$this") {
                Some(V::Object(id)) if class.eq_ignore_ascii_case("ArrayObject") => Some(*id),
                _ => None,
            }) {
                if let Some(result) = self.array_object_call(object, name, &args, caller, line) {
                    return result;
                }
            }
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
            if !self.method_visible(&caller.ctx.class, &fun) {
                let context = if caller.ctx.class.is_empty() {
                    "global scope".into()
                } else {
                    format!("scope {}", caller.ctx.class)
                };
                return self.raise_error(format!("Call to {} method {}::{}() from {context}",
                    fun.visibility, fun.ctx.class, fun.ctx.function));

            }
            let forwarded = obj.or_else(|| self.compatible_method_receiver(caller, class));
            if !fun.ctx.static_function && forwarded.is_none() {
                return self.raise_error(format!("Non-static method {}::{}() cannot be called statically",
                    fun.ctx.class, fun.ctx.function));
            }
            let called: &str = if (forward_scope || forwarded.is_some()) && obj.is_none() {
                &caller.ctx.called
            } else {
                &class
            };
            let bound = (!fun.ctx.static_function).then_some(forwarded).flatten();
            self.call_bound(fun, called, bound, call_arguments::Arguments { values: args, named }, capture_return_reference)
        } else if let Some((fun, receiver)) = self.magic_dispatch(caller, class, obj) {
            let forwarded = obj.is_none() && (receiver.is_some() || forward_scope);
            let called = if forwarded { &caller.ctx.called } else { class };
            let mut arguments = self.array();
            for value in args {
                arguments.append(value).map_err(|_| "magic positional argument")?;
            }
            for (key, value) in named {
                arguments.set(Key::bytes(key.as_bytes()), value).map_err(|_| "magic named argument")?;
            }
            let arguments = vec![text(name)?, V::Array(arguments)];
            if fun.ctx.deprecated.is_some() {
                self.deprecate_callable(&fun.ctx,Some(name))?;
                let mut ctx = fun.ctx.clone();
                ctx.deprecated = None;
                let fun = Rc::new(Function {
                    contract:fun.contract.clone(), attributes:fun.attributes.clone(), typed:fun.typed,
                    result_contract:fun.result_contract.clone(), ctx, params:fun.params.clone(), body:fun.body.clone(),
                    captures:fun.captures.iter().map(|(key,value)|(key.clone(),value.share())).collect(),
                    visibility:fun.visibility.clone(),
                });
                self.call(fun, called, receiver, arguments)
            } else {
                self.call(fun, called, receiver, arguments)
            }
        } else {
            self.raise_error(format!("Call to undefined method {class}::{name}()"))
        }
    }
    pub(super) fn closure(&mut self, fun: Rc<Function>) -> R<V> {
        let id = self.heap.object().map_err(|_| "closure limit")?;
        self.objects.insert(id, "Closure".into());
        self.closures.insert(id, fun);
        Ok(V::Object(id))
    }
    pub(super) fn invoke(&mut self, cb: &V, args: Vec<V>) -> R<V> {
        self.invoke_result(cb, args, false)
    }

    pub(super) fn invoke_result(&mut self, cb: &V, args: Vec<V>, capture_return_reference: bool) -> R<V> {
        self.invoke_bound(cb,args.into(),capture_return_reference)
    }
    pub(super) fn invoke_bound(&mut self, cb: &V, arguments: call_arguments::Arguments, capture_return_reference: bool) -> R<V> {
        let call_arguments::Arguments { values: args, named } = arguments;
        let f = Frame::default();
        match cb {
            V::Object(id) => {
                if let Some(trampoline) = self.trampolines.get(id).cloned() {
                    return self.invoke_magic_closure(trampoline, call_arguments::Arguments { values: args, named }, capture_return_reference);
                }
                if let Some((ctx, name)) = self.named_callbacks.get(id).cloned() {
                    let caller = Frame { ctx, ..Frame::default() };
                    if named.is_empty() {
                        self.named(&caller, &name, args)
                    } else if native_arguments::has_signature(&name) {
                        self.invoke_named_native(&caller, &name, call_arguments::Arguments { values: args, named }, None)
                    } else {
                        self.raise_error(format!("Unknown named parameter ${}", named[0].0))
                    }
                } else if let Some(fun) = self.closures.get(id) {
                    self.call_bound(fun.clone(), "", None, call_arguments::Arguments { values: args,named }, capture_return_reference)
                } else {
                    self.dispatch_bound(&f, cb, "__invoke", call_arguments::Arguments { values: args,named }, false, None, None, None, capture_return_reference)
                }
            }
            V::Array(a) => self.dispatch_bound(
                &f,
                a.get(&Key::int(0)).ok_or("callback receiver")?,
                &string(a.get(&Key::int(1)).ok_or("callback name")?)?,
                call_arguments::Arguments { values: args,named }, false, None, None, None, capture_return_reference,
            ),
            V::Bytes(_) => {
                let name = string(cb)?;
                if matches!(name.to_ascii_lowercase().as_str(), "extract" | "compact" | "get_defined_vars" | "func_get_args" | "func_get_arg" | "func_num_args") {
                    return self.raise_error(format!("Cannot call {name}() dynamically"));
                }
                if let Some((class,method)) = name.rsplit_once("::") {
                    self.dispatch_bound(&f,&text(class)?,method,call_arguments::Arguments { values:args,named },false,None,None,None,capture_return_reference)
                } else if let Some(fun) = self.function_at(&f.ctx,&name) {
                    self.call_bound(fun,"",None,call_arguments::Arguments{values:args,named},capture_return_reference)
                } else {
                    self.named_at(&f,&name,args,None,capture_return_reference)
                }
            }
            _ => Err("not callable".into()),
        }
    }
}
