use super::*;
impl Request {
    pub(super) fn reflect(&mut self, class: &str, props: &[(&str, V)]) -> R<ObjectId> {
        let id = self.heap.object().map_err(|_| "reflection object limit")?;
        self.objects.insert(id, class.to_owned());
        for (k, v) in props {
            self.heap
                .set_property(id, &bytes(k)?, v)
                .map_err(|_| "reflection field")?
        }
        Ok(id)
    }
    pub(super) fn class_constant_owner<'a>(
        &'a self,
        class: &'a str,
        key: &str,
    ) -> Option<&'a Class> {
        let mut owner = class;
        while let Some(decl) = self.classes.get(&owner.to_ascii_lowercase()) {
            if decl.constants.contains_key(key) && (owner.eq_ignore_ascii_case(class)
                || decl.modifiers.get(key).is_none_or(|modifiers| modifiers.inherited()))
            {
                return Some(decl);
            }
            owner = &decl.base;
        }
        None
    }

    pub(super) fn reflect_class_constant(&mut self, id: ObjectId, args: &[V]) -> R<V> {
        let class = self.object_class(args.first().ok_or("reflection constant class")?)?;
        self.ensure(&class)?;
        let key = string(args.get(1).ok_or("reflection constant name")?)?;
        let owner = self
            .class_constant_owner(&class, &key)
            .ok_or("unknown reflected constant")?;
        let name = text(&owner.declared)?;
        self.heap
            .set_property(id, &bytes("class")?, &name)
            .map_err(|_| "reflection constant class")?;
        self.heap
            .set_property(id, &bytes("name")?, &text(&key)?)
            .map_err(|_| "reflection constant name")?;
        Ok(V::Object(id))
    }

    pub(super) fn reflected_class_constant(
        &mut self,
        id: ObjectId,
        method: &str,
        args: &[V],
    ) -> R<V> {
        let name = self
            .heap
            .property(id, b"name")
            .map_err(|_| "reflection constant name")?
            .ok_or("uninitialized reflection constant")?;
        let class = self
            .heap
            .property(id, b"class")
            .map_err(|_| "reflection constant class")?
            .ok_or("uninitialized reflection constant")?;
        let owner = string(class)?;
        let key = string(name)?;
        match method {
            "getName" => Ok(name.share()),
            "getValue" => self.class_constant_value(&owner, &key),
            "getDocComment" => self.reflected_member_comment(&owner, &key),
            "hasType" | "getType" => self.reflected_constant_type(&owner, &key, method == "hasType"),
            "getAttributes" => {
                let attributes = self.classes.get(&owner.to_ascii_lowercase())
                    .and_then(|decl| decl.constant_attributes.get(&key)).cloned();
                self.declaration_attributes(
                    attributes.as_ref(),
                    args,
                    super::reflection_attributes::CLASS_CONSTANT,
                )
            }
            "getDeclaringClass" => self.new_object("ReflectionClass", vec![text(&owner)?]),
            _ => Err(format!("ReflectionClassConstant::{method} unsupported")),
        }
    }

    pub(super) fn reflection_property_type(&mut self, id: ObjectId, key: &str, check_only: bool) -> R<V> {
        let class = string(self.heap.property(id, b"class").map_err(|_| "property owner")?.ok_or("property owner")?)?;
        let owner = self.classes.get(&class.to_ascii_lowercase());
        let ty = owner.and_then(|decl| decl.field_types.get(key)).cloned();
        if check_only {
            return Ok(V::Bool(ty.is_some()));
        }
        if let Some((contract, scope)) = owner.and_then(|decl| decl.field_contracts.get(key)) {
            let reflected = super::reflection_types::ReflectedType::for_contract(contract, scope);
            return self.allocate_reflected_type(reflected);
        }
        let Some(ty) = ty else { return Ok(V::Null) };
        let name = ty.trim_start_matches('?');
        if name.contains(['&', '|']) {
            return Err("compound reflection property type unsupported".into());
        }
        let builtin = matches!(name, "int" | "string" | "float" | "bool" | "array" | "object" | "mixed" | "iterable" | "null" | "true" | "false");
        self.named_reflected_type(name, builtin, ty.starts_with('?') || matches!(name, "mixed" | "null"))
    }

    pub(super) fn parameter(
        &mut self,
        fun: Rc<Function>,
        i: usize,
        name: &str,
        args: &[V],
        caller: &Frame,
        line: Option<u32>,
    ) -> R<V> {
        let p = parts(&fun.params).nth(i).ok_or("parameter index")?;
        let j = p
            .iter()
            .position(|v| v.s().starts_with('$'))
            .ok_or("parameter")?;
        let slot = fun.params.slots().get(i).ok_or("parameter slot")?;
        let has_default = slot.default.is_some();
        let reflected = slot.contract.as_ref().map(|contract| super::reflection_types::ReflectedType::for_contract(contract, &fun.ctx));
        match name {
            "getAttributes" => self.attributes(
                &p[..j],
                &fun.ctx,
                args,
                super::reflection_attributes::PARAMETER,
            ),
            "getName" => text(&p[j].s()[1..]),
            "getPosition" => Ok(V::Int(i as i64)),
            "isVariadic" => Ok(V::Bool(slot.variadic)),
            "isPassedByReference" => Ok(V::Bool(slot.by_reference)),
            "isOptional" => Ok(V::Bool(slot.variadic || has_default && fun.params.slots()[i..].iter()
                .all(|later| later.default.is_some() || later.variadic))),
            "isDefaultValueAvailable" => Ok(V::Bool(has_default)),
            "getDefaultValue" => self.eval(
                &mut Frame {
                    ctx: fun.ctx.clone(),
                    ..Default::default()
                },
                &p[seek(p, "=")? + 1..],
            ),
            "allowsNull" => Ok(V::Bool(reflected.as_ref().is_none_or(|ty| ty.allows_null()))),
            "getDeclaringClass" => {
                if fun.ctx.class.is_empty() {
                    Ok(V::Null)
                } else {
                    self.new_object("ReflectionClass", vec![text(&fun.ctx.class)?])
                }
            }
            "isCallable" | "isArray" => {
                self.unit_deprecation_at(caller, line, &format!(
                    "Method ReflectionParameter::{name}() is deprecated since 8.0, use ReflectionParameter::getType() instead"
                ))?;
                let expected = if name == "isCallable" { "callable" } else { "array" };
                Ok(V::Bool(matches!(reflected, Some(super::reflection_types::ReflectedType::Named {
                    name, builtin: true, ..
                }) if name == expected)))
            }
            "hasType" => Ok(V::Bool(reflected.is_some())),
            "getType" => match reflected {
                Some(ty) => self.allocate_reflected_type(ty),
                None => Ok(V::Null),
            },
            _ => Err(format!("ReflectionParameter::{name}")),
        }
    }
}

impl Request {
    pub(super) fn reflected_invoke(
        &mut self,
        function: Rc<Function>,
        is_method: bool,
        name: &str,
        arguments: Vec<V>,
        mut named: Vec<(String, V)>,
    ) -> R<V> {
        let mut arguments = arguments.into_iter();
        let mut called = String::new();
        let receiver = if is_method {
            let value = arguments.next().or_else(|| {
                let index = named.iter().position(|(name, _)| name == "object")?;
                Some(named.remove(index).1)
            }).ok_or("missing reflected method receiver")?;
            if function.ctx.static_function {
                called = match value {
                    V::Object(id) => self.object_class(&V::Object(id))?,
                    _ => function.ctx.class.clone(),
                };
                None
            } else {
                let V::Object(id) = value else {
                    return Err("reflected method requires an object".into());
                };
                called = self.object_class(&V::Object(id))?;
                if !self.is_a(&called, &function.ctx.class) {
                    return Err("reflected method receiver class".into());
                }
                Some(id)
            }
        } else {
            None
        };
        let args = if name == "invokeArgs" {
            let container = arguments.next().ok_or("missing reflected arguments")?;
            if arguments.next().is_some() || !matches!(container, V::Array(_)) {
                return Err("reflected arguments must be an array".into());
            }
            self.bind_evaluated_arguments(Some(&function), &container, false)?
        } else if named.is_empty() {
            arguments.collect::<Vec<_>>().into()
        } else {
            let container = self.reflect_arguments(arguments, named)?;
            self.bind_evaluated_arguments(Some(&function), &container, false)?
        };
        let result = self.call_bound(function, &called, receiver, args, false)?;
        self.dynamic_return(result)
    }

    pub(super) fn reflected_instantiation_error(
        &mut self, reflector: ObjectId, method: &str, arguments: Vec<V>, message: String,
    ) -> R<V> {
        let mut context = Context::default();
        context.class = "ReflectionClass".into();
        context.function = method.into();
        context.method = format!("ReflectionClass::{method}");
        self.call_trace.enter(&context, Some(reflector), arguments.into())?;
        let result = self.raise_error(message);
        self.call_trace.leave();
        result
    }

    pub(super) fn reflected_new_instance(
        &mut self,
        class: &str,
        method: &str,
        mut args: Vec<V>,
        named: Vec<(String, V)>,
    ) -> R<V> {
        let constructor = self.method(class, "__construct");
        if constructor.as_ref().is_some_and(|constructor| constructor.visibility != "public") {
            return self.native_exception("ReflectionException", format!("Access to non-public constructor of class {class}"));
        }
        let bound = if method == "newInstanceArgs" {
            let container = if args.is_empty() {
                V::Array(self.array())
            } else if args.len() == 1 && matches!(args[0], V::Array(_)) {
                args.remove(0)
            } else {
                return Err("ReflectionClass::newInstanceArgs expects an array".into());
            };
            if constructor.is_none() && matches!(&container, V::Array(array) if !array.is_empty()) {
                return self.native_exception("ReflectionException", format!("Class {class} does not have a constructor, so you cannot pass any constructor arguments"));
            }
            self.bind_evaluated_arguments(constructor.as_deref(), &container, false)?
        } else if named.is_empty() {
            args.into()
        } else {
            let container = self.reflect_arguments(args, named)?;
            self.bind_evaluated_arguments(constructor.as_deref(), &container, false)?
        };
        self.new_object_bound(class, bound)
    }

    fn reflect_arguments(
        &mut self,
        args: impl IntoIterator<Item = V>,
        named: Vec<(String, V)>,
    ) -> R<V> {
        let mut output = self.array();
        for value in args {
            output.append(value).map_err(|_| "reflected positional argument")?;
        }
        for (name, value) in named {
            output.set(Key::bytes(name.as_bytes()), value).map_err(|_| "reflected named argument")?;
        }
        Ok(V::Array(output))
    }
}


pub(super) fn reflected_comment(comment: Option<&[u8]>) -> R<V> {
    match comment {
        Some(raw) => Ok(V::Bytes(ByteString::from_bytes(raw, DEFAULT_LIMITS.string_bytes)
            .map_err(|_| "reflection doc comment")?)),
        None => Ok(V::Bool(false)),
    }
}

impl Request {
    pub(super) fn reflected_member_comment(&self, owner: &str, name: &str) -> R<V> {
        let comment = self.lookup_declared_type(owner).and_then(|class|
            class.member_comments.get(name).map(Rc::as_ref));
        reflected_comment(comment)
    }

    pub(super) fn reflection_read_constant(&mut self, subject: &str, key: &str, exists: bool) -> R<V> {
        let owner = self.class_constant_owner(subject, key).map(|class| class.declared.clone());
        match owner {
            Some(_) if exists => Ok(V::Bool(true)),
            Some(owner) => self.class_constant_value(&owner, key),
            None => Ok(V::Bool(false)),
        }
    }

    pub(super) fn reflected_default_properties(&self, subject: &str) -> R<V> {
        let mut defaults = self.array();
        for static_fields in [true, false] {
            let mut seen = HashSet::new();
            let mut owner = subject;
            while let Some(class) = self.lookup_declared_type(owner) {
                let fields = if static_fields { &class.static_order } else { &class.field_order };
                for name in fields {
                    if !owner.eq_ignore_ascii_case(subject)
                        && class.visibility.get(name).is_some_and(|value| value == "private") {
                        continue;
                    }
                    if !seen.insert(name.as_str()) {
                        continue;
                    }
                    let value = if static_fields {
                        class.static_defaults.get(name).or_else(|| class.statics.get(name))
                    } else {
                        class.fields.get(name)
                    };
                    if let Some(value) = value.filter(|value| !matches!(value, V::Undefined)
                        && (static_fields || !class.no_field_default.contains(name)
                            || !class.field_types.contains_key(name))) {
                        defaults.set(Key::bytes(name.as_bytes()), value.share()).map_err(|_| "reflected defaults")?;
                    }
                }
                owner = &class.base;
            }
        }
        Ok(V::Array(defaults))
    }

    pub(super) fn reflected_interfaces(&mut self, subject: &str, objects: bool) -> R<V> {
        let mut owners = Vec::new();
        let mut owner = subject;
        while let Some(class) = self.lookup_declared_type(owner) {
            if class.kind == "trait" {
                return Ok(V::Array(self.array()));
            }
            owners.push(owner);
            owner = &class.base;
        }
        if !owner.is_empty() {
            owners.push(owner);
        }
        let mut interface_names = Vec::new();
        let mut known = HashSet::new();
        for owner in owners.into_iter().rev() {
            let mut next = Vec::new();
            append_interface_parents(self, owner, &mut next);
            let mut pending = std::collections::VecDeque::from(next);
            while let Some(name) = pending.pop_front() {
                if !known.insert(name.to_ascii_lowercase()) {
                    continue;
                }
                append_interface_parents(self, &name, &mut pending);
                interface_names.push(name);
            }
        }
        let mut array = self.array();
        for name in interface_names {
            if objects {
                let value = self.new_object("ReflectionClass", vec![text(&name)?])?;
                array.set(Key::bytes(name.as_bytes()), value).map_err(|_| "reflected interfaces")?;
            } else {
                array.append(text(&name)?).map_err(|_| "reflected interface names")?;
            }
        }
        Ok(V::Array(array))
    }
}

fn append_interface_parents(request: &Request, owner: &str, result: &mut impl Extend<String>) {
    if let Some(class) = request.lookup_declared_type(owner) {
        result.extend(class.interfaces.iter().map(|name|
            request.lookup_declared_type(name).map_or_else(|| name.clone(), |item| item.declared.clone())));
    } else if super::super::exceptions::ThrowableClass::named(owner.as_bytes()).is_some() {
        result.extend(["Throwable".to_owned()]);
    } else {
        result.extend(super::introspection::builtin_parents(&owner.to_ascii_lowercase()).iter()
            .filter(|name| super::introspection::builtin_class_kind(name) == Some("interface"))
            .map(|name| (*name).to_owned()));
    }
}
