use super::mano_amiga::rank;
use super::*;
use super::super::var_dump::RuntimeNames;
pub(super) use super::arithmetic::binary;
fn literal(raw: &str) -> R<V> {
    if raw.len() <= SOURCE_LIMIT && !raw.as_bytes().contains(&b'\\') {
        text(raw)
    } else {
        text(&decode(raw, false)?)
    }
}
pub(super) fn global(n: &str) -> bool {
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
pub(super) enum Access {
    Read,
    Isset,
    Coalesce,
}
pub(super) enum Place {
    Var(String),
    Global(String),
    Static(String, String),
    Property(ObjectId, String),
}
impl Request {
    pub(super) fn run_accessor(&mut self, o: ObjectId, a: &Accessor, value: Option<V>) -> R<V> {
        self.run_accessor_result(o, a, value, false)
    }
    fn run_accessor_result(&mut self, o: ObjectId, accessor: &Accessor, value: Option<V>, capture: bool) -> R<V> {
        self.run_accessor_arguments(o, accessor, value.into_iter().collect(), capture)
    }

    pub(super) fn run_accessor_arguments(&mut self, object: ObjectId, accessor: &Accessor, args: Vec<V>, capture: bool) -> R<V> {
        let mut frame = Frame::for_call(accessor.ctx.clone(), args.into(), capture, 2);
        frame.ctx.called = self.objects.get(&object).ok_or("accessor class")?.clone();
        frame.vars.insert("$this".into(), V::Object(object));
        let site = self.call_trace.site;
        let trace = self.hook_trace_arguments(accessor, &frame.args)?;
        self.call_trace.enter(&frame.ctx, Some(object), trace)?;
        let result = self.run_hook_body(frame, accessor, object);
        self.call_trace.leave();
        self.call_trace.site = site;
        result
    }
    fn run_hook_body(&mut self, mut frame: Frame, accessor: &Accessor, object: ObjectId) -> R<V> {
        let setter = accessor.ctx.function.ends_with("::set");
        if setter {
            let Some(value) = frame.args.first() else {
                return self.missing_parameter(&frame.ctx, 0, 1, 1);
            };
            let mut value = self.heap.dereference(value).map_err(|_| "hook argument")?.share();
            if let Some(contract) = &accessor.parameter_contract {
                value = self.check_parameter(
                    &frame, contract, &accessor.parameter, 0, value, self.call_trace.caller_strict(),
                )?;
            }
            frame.vars.insert(accessor.parameter.clone(), value);
        }
        let returned = if accessor.body.is_generator() {
            let scope = frame.ctx.clone();
            let generated = self.generator(frame, accessor.body.code.clone())?;
            return match accessor.result_contract.as_deref() {
                Some(contract) => self.check_result(&scope, contract, Some(generated)),
                None => Ok(generated),
            };
        } else if accessor.short {
            let result = if frame.capture_return_reference && accessor.ctx.returns_ref {
                let body = &accessor.body.code;
                let place = s(body, 0).starts_with('$')
                    && (body.len() == 1 || s(body, body.len().saturating_sub(2)) == "->"
                        || body.last().is_some_and(|token| token.s() == "["));
                if place {
                    self.bind_argument(&mut frame, body)
                } else {
                    self.eval_reference(&mut frame, body)
                }
            } else {
                self.eval(&mut frame, &accessor.body.code)
            }?;
            if setter {
                let value = self.checked_field_value(object, &accessor.ctx.property, result)?;
                self.heap.set_property(object, &bytes(&accessor.ctx.property)?, &value)
                    .map_err(|_| "hook write")?;
                return Ok(V::Null);
            }
            Some(result)
        } else {
            match self.block(&mut frame, &accessor.body.code)? {
                Flow::Return(value) => Some(value),
                Flow::Next => None,
                _ => return Err("hook flow".into()),
            }
        };
        match accessor.result_contract.as_deref() {
            Some(contract) => self.check_result(&frame.ctx, contract, returned),
            None => Ok(returned.unwrap_or(V::Null)),
        }
    }
    pub(super) fn property(&mut self, f: &Frame, o: ObjectId, k: &str, access: Access, last: bool) -> R<V> {
        if self.pending_lazy(o) && !self.has_backed_field(o, k) {
            if let Some(accessor) = self.accessor(f, o, k, false)? {
                return self.run_accessor(o, &accessor, None);
            }
            if access != Access::Read {
                if let Some(value) = self.hook(o, k, "__isset", None)? {
                    if !yes(&value)? { return Ok(V::Null); }
                    if last && access == Access::Isset { return Ok(V::Bool(true)); }
                }
            }
            if let Some(value) = self.hook(o, k, "__get", None)? {
                return Ok(value);
            }
        }
        let receiver = o;
        let o = self.lazy_property_access(o, k)?;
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
                if self.lazy_type(o, k).is_some() {
                    if access != Access::Read { return Ok(V::Null); }
                    let class = self.object_class(&V::Object(o))?;
                    let owner = self.reflected_property_owner(&class, k).map_or(class.as_str(), |owner| owner.declared.as_str());
                    return self.raise_error(format!("Typed property {owner}::${k} must not be accessed before initialization"));
                }
            }
        }
        if access != Access::Read {
            let Some(exists) = self.hook(receiver, k, "__isset", None)? else {
                return Ok(V::Null);
            };
            if !yes(&exists)? {
                return Ok(V::Null);
            }
            if last && access == Access::Isset {
                return Ok(V::Bool(true));
            }
        }
        if let Some(v) = self.hook(receiver, k, "__get", None)? {
            return Ok(v);
        }
        if !visible {
            let class = self.object_class(&V::Object(o))?;
            let names = Names(&self.objects, &self.classes, &self.object_maps, &self.lazy_objects, &self.array_objects, &self.streams);
            let (owner, visibility) = names.field_owner(o, k.as_bytes()).unwrap_or((&class, "private"));
            return self.raise_error(format!("Cannot access {visibility} property {owner}::${k}"));
        }
        let class = self.object_class(&V::Object(o))?;
        self.unit_warning(f, None, &format!("Undefined property: {class}::${k}"))?;
        Ok(V::Null)
    }
    pub(super) fn read_indirect_property(
        &mut self, frame: &Frame, object: ObjectId, name: &str, mode: Access,
    ) -> R<V> {
        let object = self.lazy_property_access(object, name)?;
        let class = self.object_class(&V::Object(object))?;
        let stored = self.heap.property(object, name.as_bytes()).map_err(|_| "property")?;
        let backing = stored.is_some_and(|value| !matches!(value, V::Undefined));
        if backing || self.reflected_property_owner(&class, name).is_some()
            || self.method(&class, "__get").is_some() || !self.visible(object, name, frame)
        {
            let value = self.property(frame, object, name, Access::Read, true)?;
            return self.dynamic_return(value);
        }
        if mode == Access::Read {
            self.unit_warning(frame, None, &format!("Undefined property: {class}::${name}"))?;
        }
        self.write_field(frame, object, name, V::Null)?;
        Ok(V::Null)
    }

    pub(super) fn read_iterated_property(
        &mut self, frame: &Frame, object: ObjectId, name: &str, by_reference: bool,
    ) -> R<Option<V>> {
        let class = self.object_class(&V::Object(object))?;
        let accessor = self.reflected_property_owner(&class, name);
        let has_field = self.heap.property(object, name.as_bytes())
            .map_err(|_| "iteration field")?.is_some_and(|value| !matches!(value, V::Undefined));
        let has_getter = {
            let mut owner = class.as_str();
            let mut found = false;
            while let Some(declaration) = self.lookup_declared_type(owner) {
                if declaration.hooks.contains_key(&(name.to_owned(), false)) {
                    found = true;
                    break;
                }
                owner = &declaration.base;
            }
            found
        };
        if !has_field && !has_getter {
            return Ok(None);
        }
        if !by_reference {
            if has_getter {
                return self.property(frame, object, name, Access::Read, true).map(Some);
            }
            return Ok(self.heap.property(object, name.as_bytes())
                .map_err(|_| "iteration field")?.map(V::share));
        }
        if accessor.is_some_and(|owner| owner.hook_contract.readonly.contains(name)) {
            return self.raise_error(format!("Cannot acquire reference to readonly property {class}::${name}"));
        }
        if let Some(value) = self.check_field_reference(frame, &class, object, name)? {
            return Ok(Some(value));
        }
        if let Some(getter) = self.accessor(frame, object, name, false)? {
            if !getter.ctx.returns_ref {
                return self.raise_error(format!("Cannot create reference to property {class}::${name}"));
            }
            return self.run_accessor_result(object, &getter, None, true).map(Some);
        }
        if !has_field {
            return Ok(None);
        }
        let reference = self.heap.reference_property_at(object, &bytes(name)?, None)
            .map_err(|_| "iterator property reference")?;
        self.note_property_reference(object, name, reference);
        Ok(Some(V::Reference(reference)))
    }

    pub(super) fn json_read_hooks(&mut self, object: ObjectId, fields: &mut PhpArray) -> R<()> {
        let frame = Frame::default();
        let class = self.objects.get(&object).ok_or("JSON hook class")?;
        let mut class = class.as_str();
        let mut seen = HashSet::new();
        let mut names = Vec::new();
        while let Some(declaration) = self.lookup_declared_type(class) {
            if !declaration.hooks.is_empty() {
                for key in &declaration.property_order {
                    if declaration.hooks.contains_key(&(key.clone(),false))
                        && seen.insert(key.clone()) && self.visible(object, key, &frame)
                    {
                        names.push(key.clone());
                    }
                }
            }
            class = &declaration.base;
        }
        for property in names {
            let value = self.property(&frame, object, &property, Access::Read, true)?;
            fields.set(Key::bytes(property.as_bytes()), value).map_err(|_| "JSON hook field")?;
        }
        Ok(())
    }

    fn has_backed_field(&self, o: ObjectId, key: &str) -> bool {
        self.heap.property(o, key.as_bytes()).is_ok_and(|value| value.is_some())
    }
    pub(super) fn write_field(&mut self, f: &Frame, o: ObjectId, k: &str, value: V) -> R<()> {
        let remove = matches!(value, V::Undefined);
        if remove && self.visible(o, k, f)
            && !(f.ctx.property == k && matches!(f.vars.get("$this"), Some(V::Object(id)) if *id == o))
        {
            let class = self.object_class(&V::Object(o))?;
            if let Some(owner) = self.hooked_property_owner(&class, k) {
                return self.raise_error(format!("Cannot unset hooked property {owner}::${k}"));
            }
        }
        if self.pending_lazy(o) && !self.has_backed_field(o, k) {
            if let Some(accessor) = self.accessor(f, o, k, true)? {
                let class = self.object_class(&V::Object(o))?;
                self.check_field_write(f,&class,o,k,remove)?;
                self.run_accessor(o, &accessor, Some(value))?;
                return Ok(());
            }
            let handled = if matches!(value, V::Undefined) {
                self.hook(o, k, "__unset", None)?
            } else {
                self.hook(o, k, "__set", Some(value.share()))?
            };
            if handled.is_some() { return Ok(()); }
        }
        let receiver = o;
        let o = self.lazy_property_access(o, k)?;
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
        if class == "Closure" && !remove {
            return self.raise_error(format!("Cannot create dynamic property Closure::${k}"));
        }
        self.check_field_write(f,&class,o,k,remove)?;
        if visible && !remove {
            if let Some(a) = self.accessor(f, o, k, true)? {
                self.run_accessor(o, &a, Some(value))?;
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
                self.hook(receiver, k, "__unset", None)?
            } else {
                self.hook(receiver, k, "__set", Some(value.share()))?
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
            if let Some(cell) = self.property_reference_id(o,k) {
                self.note_property_reference(o,k,cell);
                return self.assign_tracked_reference(cell,&value);
            }
            let value = self.checked_field_value(o, k, value)?;
            self.heap.set_property(o, &bytes(k)?, &value).map_err(|_| "property write")?;
            if self.clone_writes.contains_key(&o) && self.reflected_property_owner(&class, k)
                .is_some_and(|owner| owner.hook_contract.readonly.contains(k))
            {
                self.clone_writes.get_mut(&o).ok_or("clone write scope")?.insert(k.into());
            }
            Ok(())
        }
    }
    fn check_variable_increment(&mut self, f: &Frame, place: &Tokens, value: &V, increment: bool) -> R<()> {
        if !matches!((value, increment), (V::Int(i64::MAX), true) | (V::Int(i64::MIN), false)) {
            return Ok(());
        }
        let [token] = place else { return Ok(()) };
        let name = token.s();
        if !name.starts_with('$') || variable_names::indirect(name) {
            return Ok(());
        }
        let slots = if self.uses_global_slot(f, name) { &self.globals } else { &f.vars };
        if let Some(V::Reference(cell)) = slots.get(name) {
            self.check_property_increment(None, Some(*cell), value, increment)?;
        }
        Ok(())
    }

    pub(super) fn read_variable(&mut self, f: &Frame, name: &str) -> R<V> {
        self.read_variable_mode(f, name, Access::Read)
    }
    pub(super) fn uses_global_slot(&self, frame: &Frame, name: &str) -> bool {
        global(name) || frame.entry && self.globals.contains_key(name)
    }

    pub(super) fn read_variable_mode(&mut self, f: &Frame, name: &str, access: Access) -> R<V> {
        let vars = if self.uses_global_slot(f, name) { &self.globals } else { &f.vars };
        if let Some(value) = vars.get(name) {
            let value = self.heap.dereference(value).map_err(|_| "variable reference")?;
            if !matches!(value, V::Undefined) {
                return Ok(value.share());
            }
        }
        if access == Access::Read {
            if name == "$this" {
                return self.raise_error("Using $this when not in object context".into());
            }
            self.unit_warning(f, None, &format!("Undefined variable {name}"))?;
        }
        Ok(V::Null)
    }
    fn read_global_slot(&mut self, frame: &Frame, name: &str, access: Access) -> R<V> {
        let value = self.globals.get(name).map_or(V::Undefined, V::share);
        let value = self.dynamic_return(value)?;
        if !matches!(value, V::Undefined) {
            return Ok(value);
        }
        if access == Access::Read {
            self.unit_warning(frame, None, &format!("Undefined global variable {name}"))?;
        }
        Ok(V::Null)
    }

    fn read(&mut self, f: &Frame, p: &Place) -> R<V> {
        Ok(match p {
            Place::Var(k) => self.read_variable(f, k)?,
            Place::Global(k) => self.read_global_slot(f, k, Access::Read)?,
            Place::Property(o, k) => self.property(f, *o, k, Access::Read, true)?,
            Place::Static(c, k) => self.static_value(c,k)?,
        })
    }
    pub(super) fn static_owner(&mut self, f: &Frame, class: &str, key: &str, is_const: bool) -> R<String> {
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
                if is_const && decl.kind == "trait" {
                    let owner = &decl.declared;
                    return self.raise_error(format!("Cannot access trait constant {owner}::{key} directly"));
                }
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
                if !is_const && decl.kind == "trait" {
                    let owner = &decl.declared;
                    let message = format!(
                        "Accessing static trait property {owner}::${key} is deprecated, it should only be accessed on a class using the trait"
                    );
                    self.unit_deprecation(f, &message)?;
                }
                return Ok(id);
            }
            id = decl.base.to_ascii_lowercase()
        }
        Err(format!("unknown static {class}::{key}"))
    }
    pub(super) fn static_class(&mut self, receiver: &V) -> R<String> {
        if matches!(receiver, V::Bytes(_) | V::Object(_)) && self.resource(receiver).is_none() {
            return self.object_class(receiver);
        }
        self.raise_error("Class name must be a valid object or a string".into())
    }
    pub(super) fn static_field_name(&mut self, frame: &mut Frame, field: &T) -> R<String> {
        let name = self.variable_name(frame, field, false)?;
        name.strip_prefix('$').map(str::to_owned).ok_or("static field".into())
    }
    pub(super) fn target(&mut self, f: &mut Frame, t: &Tokens) -> R<V> {
        if s(t, 0).starts_with('$') || s(t, 0) == "(" || seek(t, "::").is_ok() {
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
    pub(super) fn field_name(&mut self, f: &mut Frame, x: &T) -> R<String> {
        let value = if x.s() == "{" {
            self.eval(f, x.body())?
        } else if x.s().starts_with('$') {
            let name = self.variable_name(f, x, false)?;
            self.read_variable(f, &name)?
        } else {
            return Ok(x.s().into());
        };
        self.variable_key(f, value)
    }

    pub(super) fn assign(&mut self, f: &mut Frame, t: &Tokens, v: V) -> R<()> {
        self.assign_value(f, t, v).map(|_| ())
    }

    fn assign_value(&mut self, f: &mut Frame, t: &Tokens, v: V) -> R<Option<V>> {
        if destructuring::pattern(t).is_some() {
            return self.destructure(f, t, &mut v.share(), 0).map(|()| None);
        }
        if !matches!(v, V::Undefined) {
            if let Some(location) = call_result_dimensions::location(t) {
                return location.write(self, f, |_, _| Ok(v)).map(Some);
            }
        }
        let mut end = t.len();
        while end > 0 && s(t, end - 1) == "[" {
            end -= 1
        }
        let p = if end == 1 && s(t, 0) == "$GLOBALS" && s(t, 1) == "[" {
            if t[1].body().is_empty() {
                return self.raise_error("Cannot append to $GLOBALS".into());
            }
            end += 1;
            Place::Global(self.global_name(f, t[1].body())?)
        } else if end == 1 && s(t, 0).starts_with('$') {
            Place::Var(self.variable_name(f, &t[0], true)?)
        } else if end >= 3 && s(t, end - 2) == "->" {
            let receiver = self.property_receiver(f, &t[..end - 2])?;
            let name = self.field_name(f, &t[end - 1])?;
            let target = receiver.read_mode(self, f, Access::Coalesce)?;
            let action = if end < t.len() { "modify" } else { "assign" };
            Place::Property(self.property_write_object(target, &name, action)?, name)
        } else if end >= 3 && s(t, end - 2) == "::" {
            let target = self.target(f, &t[..end - 2])?;
            let key = self.static_field_name(f, &t[end - 1])?;
            let class = self.static_class(&target)?;
            Place::Static(self.static_owner(f, &class, &key, false)?, key)
        } else {
            return Err(format!("unsupported assignment {}", spelling(t)));
        };
        let value = if end < t.len() {
            if t.len() - end > 32 {
                return Err("index depth".into());
            }
            let mut hook_cell = None;
            let mut root = match &p {
                Place::Var(name) => self.read_variable_mode(f, name, Access::Coalesce)?,
                Place::Global(name) => self.read_global_slot(f, name, Access::Coalesce)?,
                Place::Property(object, field) => {
                    let object = self.lazy_property_access(*object, field)?;
                    self.check_readonly_indirection(object, field)?;
                    let class = self.object_class(&V::Object(object))?;
                    if object_map_contracts::rejects_dynamic_properties(&class) {
                        return self.raise_error(format!("Cannot create dynamic property {class}::${field}"));
                    }
                    if self.visible(object, field, f) {
                        if let Some(hook) = self.accessor(f, object, field, false)? {
                            let result = self.run_accessor_result(object, &hook, None, hook.ctx.returns_ref)?;
                            if let V::Reference(cell) = result {
                                hook_cell = Some(cell);
                                self.dynamic_return(result)?
                            } else if matches!(result, V::Object(_)) {
                                result
                            } else {
                                return self.raise_error(format!(
                                    "Indirect modification of {}::${field} is not allowed", hook.ctx.class,
                                ));
                            }
                        } else {
                            self.read(f, &p)?
                        }
                    } else {
                        self.read(f, &p)?
                    }
                }
                _ => self.read(f, &p)?,
            };
            if let V::Bytes(bytes) = root {
                let (updated, assigned) = self.write_string_dimension(f, bytes, &t[end..], v)?;
                if let Some(bytes) = updated {
                    if let Some(cell) = hook_cell {
                        self.assign_tracked_reference(cell, &V::Bytes(bytes))?;
                    } else {
                        self.store_place(f, p, V::Bytes(bytes))?;
                    }
                }
                return Ok(Some(assigned));
            }
            let dimensions = &t[end..];
            if !matches!(v, V::Undefined)
                && dimensions.len() > 1
                && (!matches!(root, V::Object(_))
                    || dimensions[..dimensions.len() - 1].iter().any(|dimension| dimension.body().is_empty()))
            {
                let path = self.capture_array_keys(f, dimensions)?;
                let assigned = self.write_array_elements(f, &mut root, &path, &v)?;
                if let Some(cell) = hook_cell {
                    self.assign_tracked_reference(cell, &root)?;
                } else {
                    self.store_place(f, p, root)?;
                }
                return Ok(Some(assigned));
            }
            if let V::Object(object) = root {
                if t.len() - end > 1 && self.object_class(&root)?.eq_ignore_ascii_case("WeakMap") {
                    self.write_weak_map_dimensions(f, object, &t[end..], v)?;
                    return Ok(None);
                }
                for x in &t[end..t.len() - 1] {
                    if !matches!(root, V::Object(_))
                        || !self.is_a(&self.object_class(&root)?, "ArrayAccess")
                    {
                        return Err("indirect modification".into());
                    }
                    let offset = self.map_write_offset(f, &root, x.body())?;
                    root = self.dispatch(f, &root, "offsetGet", vec![offset])?;
                }
                let end = t.len() - 1;
                if !matches!(root, V::Object(_))
                    || !self.is_a(&self.object_class(&root)?, "ArrayAccess")
                {
                    return Err("indirect offset write".into());
                }
                let offset = self.map_write_offset(f, &root, t[end].body())?;
                if matches!(v, V::Undefined) {
                    self.dispatch(f, &root, "offsetUnset", vec![offset])?;
                } else {
                    self.dispatch(f, &root, "offsetSet", vec![offset, v])?;
                }
                return Ok(None);
            }
            let mut keys = Vec::new();
            for (i, x) in t[end..].iter().enumerate() {
                if x.body().is_empty() && i + end == t.len() - 1 {
                    break;
                }
                let value = self.eval(f,x.body())?;
                keys.push(self.array_key(f,&value)?);
            }
            if matches!(v, V::Undefined) {
                if keys.len() != t.len() - end {
                    return Err("missing unset key".into());
                }
                if let Some((_, parents)) = keys.split_last() {
                    if super::super::array_path::false_on_write_path(&root, parents) {
                        self.false_array_deprecation(f)?;
                    }
                }
                if let V::Array(a) = &mut root {
                    if let Place::Var(name) = &p {
                        if keys.len() == 1 && f.live.active(name) {
                            self.work = self.work.checked_sub(a.len()).ok_or("unset work")?;
                            if let Some(pos) = (0..a.len()).find(|&i| a.entry(i).is_some_and(|(k,_)| k==keys[0])) {
                                f.live.edit(name, pos, 1, 0);
                            }
                        }
                    }
                    super::super::unset_path(a, &keys).map_err(|_| "unset path")?;
                }
            } else {
                let last = if keys.len() == t.len() - end {
                    keys.pop()
                } else {
                    None
                };
                if !matches!(v, V::Reference(_)) {
                    if let Some(id) = super::aliases::leaf(&self.heap, &root, &keys, last.as_ref()) {
                        return self.assign_tracked_reference(id,&v).map(|()| None);
                    }
                }
                if super::super::array_path::false_on_write_path(&root, &keys) {
                    self.false_array_deprecation(f)?;
                }
                // Drop the temporary read handle before updating an unchanged
                // local slot. Shared arrays still use DataCore copy-on-write.
                if let (Place::Var(name),V::Array(snapshot))=(&p,&root) {
                    if keys.is_empty() && !f.locals.contains_key(name) {
                        let vars=if global(name){&mut self.globals}else{&mut f.vars};
                        if let Some(slot @ V::Array(_))=vars.get_mut(name) {
                            if matches!(&*slot,V::Array(current) if current.shares_storage(snapshot)){
                                drop(root);
                                return super::super::set_array_value(slot,&keys,last,v,self.mode)
                                    .map(|()| None).map_err(|e|format!("array assignment {e:?}"));
                            }
                        }
                    }
                }
                match super::super::set_array_value(&mut root, &keys, last, v, self.mode) {
                    Err(super::super::Error::UnsupportedOperands) =>
                        return self.raise_error("Cannot use a scalar value as an array".into()),
                    result => result.map_err(|error| format!("array assignment {error:?}"))?,
                }

            }
            if let Some(cell) = hook_cell {
                return self.assign_tracked_reference(cell, &root).map(|()| None);
            }
            root
        } else {
            v
        };
        self.store_place(f, p, value).map(|()| None)
    }

    pub(super) fn store_place(&mut self, f: &mut Frame, p: Place, value: V) -> R<()> {
        match p {
            Place::Global(k) => return self.write_global_slot(f, k, value),
            Place::Var(k) => {
                if f.entry && self.globals.contains_key(&k) {
                    return self.write_global_slot(f, k, value);
                }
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
                        let id = *id;
                        return self.assign_tracked_reference(id,&value);
                    }
                }
                dst.insert(k, value);
            }
            Place::Static(c,k) => { self.write_static(f, &c, &k, value)?; },
            Place::Property(o, k) => self.write_field(f, o, &k, value)?,
        }
        Ok(())
    }
    pub(super) fn interpolation_offset(&mut self, frame: &Frame, value: &V, key: &V) -> R<V> {
        self.read_offset(frame, value, key, Access::Read)
    }
    pub(super) fn warn_undefined_array_key(&mut self, frame: &Frame, slot: &Key) -> R<()> {
        let name = if let Some(number) = slot.as_int() {
            number.to_string()
        } else {
            let raw = slot.as_bytes().unwrap_or(b"");
            format!("\"{}\"", String::from_utf8_lossy(raw))
        };
        self.unit_warning(frame, None, &format!("Undefined array key {name}"))
    }

    pub(super) fn read_offset(&mut self, frame: &Frame, value: &V, original_key: &V, access: Access) -> R<V> {
        if matches!(value, V::Array(_) | V::Bytes(_)) && matches!(original_key, V::Array(_) | V::Object(_))
            && !(matches!(value,V::Array(_)) && self.resource(original_key).is_some()) {
            if access != Access::Read {
                return Ok(V::Null);
            }
            let kind = self.value_type(original_key)?;
            let container = if matches!(value, V::Array(_)) { "array" } else { "string" };
            return self.native_exception("TypeError", format!("Cannot access offset of type {kind} on {container}"));
        }
        match value {
            V::Array(array) => {
                let slot = self.array_key(frame,original_key)?;
                if let Some(value) = array.get(&slot) {
                    return self.heap.dereference(value).map(V::share).map_err(|_| "offset reference".into());
                }
                if access == Access::Read {
                    self.warn_undefined_array_key(frame, &slot)?;
                }
                Ok(V::Null)
            }
            V::Bytes(bytes) => {
                let Some(index) = self.string_offset_index(frame,original_key,access!=Access::Read)? else {
                    return Ok(V::Null);
                };
                let raw = bytes.as_bytes();
                let position = if index < 0 { raw.len() as i64 + index } else { index };
                if let Some(&byte) = raw.get(position as usize) {
                    return Ok(V::Bytes(ByteString::from_bytes(&[byte],1).map_err(|_|"offset")?));
                }
                if access != Access::Read { return Ok(V::Null); }
                self.unit_warning(frame,None,&format!("Uninitialized string offset {index}"))?;
                text("")
            }
            V::Object(id) if !self.streams.contains_key(id) => {
                let class = self.object_class(value)?;
                self.raise_error(format!("Cannot use object of type {class} as array"))
            }
            _ => {
                if access == Access::Read {
                    let kind = match value {
                        V::Bool(true) => "true".into(),
                        V::Bool(false) => "false".into(),
                        _ => self.value_type(value)?,
                    };
                    self.unit_warning(frame, None, &format!("Trying to access array offset on {kind}"))?;
                }
                Ok(V::Null)
            }
        }
    }
    pub(super) fn assign_list_reference(
        &mut self, frame: &mut Frame, target: &Tokens, reference: crate::ReferenceId,
    ) -> R<()> {
        if target.len() == 1 && s(target, 0).starts_with('$') {
            let name = self.variable_name(frame, &target[0], true)?;
            if name == "$this" {
                return self.raise_error("Cannot re-assign $this".into());
            }
            let vars = if self.uses_global_slot(frame, &name) { &mut self.globals } else { &mut frame.vars };
            vars.insert(name,V::Reference(reference));
            return Ok(());
        }
        if target.len() > 2 && s(target, target.len()-2) == "->" {
            let V::Object(id) = self.eval(frame, &target[..target.len()-2])? else {
                return Err("list reference property receiver".into());
            };
            let field = self.field_name(frame, &target[target.len()-1])?;
            let id = self.lazy_property_access(id, &field)?;
            let class = self.object_class(&V::Object(id))?;
            self.check_readonly_indirection(id, &field)?;
            if self.is_a(&class, "UnitEnum") {
                return self.raise_error(format!("Cannot indirectly modify readonly property {class}::${field}"));
            }
            if !self.visible(id, &field, frame) {
                return Err("list reference property access".into());
            }
            self.check_field_write(frame, &class, id, &field, false)?;
            if self.accessor(frame,id,&field,false)?.is_some() || self.accessor(frame,id,&field,true)?.is_some() {
                return self.raise_error("Cannot assign by reference to overloaded object".into());
            }
            return self.bind_tracked_property(id,&field,reference);
        }
        self.assign(frame, target, V::Reference(reference))
    }

    pub(super) fn bind_argument(&mut self, f: &mut Frame, t: &Tokens) -> R<V> {
        self.bind_reference_source(f, t, false)
    }

    pub(super) fn assign_property_reference(
        &mut self, frame: &mut Frame, object: ObjectId, name: &str, cell: crate::lifecycle::ReferenceId,
    ) -> R<V> {
        self.check_readonly_indirection(object, name)?;
        if !self.visible(object, name, frame) {
            return Err("invalid property reference".into());
        }
        if let Some(hook) = self.accessor(frame, object, name, false)? {
            self.run_accessor_result(object, &hook, None, hook.ctx.returns_ref)?;
            return self.raise_error("Cannot assign by reference to overloaded object".into());
        }
        if self.accessor(frame, object, name, true)?.is_some() {
            return self.raise_error("Cannot assign by reference to overloaded object".into());
        }
        let previous = self.replaced_field_finalizer(object, name)?;
        self.bind_tracked_property(object, name, cell)?;
        self.finish_replacement(frame, previous, &[V::Object(object), V::Reference(cell)])?;
        self.dynamic_return(V::Reference(cell))
    }

    fn bind_variable_reference(&mut self, frame: &mut Frame, name: &str) -> R<V> {
        let vars = if self.uses_global_slot(frame, name) {
            &mut self.globals
        } else {
            &mut frame.vars
        };
        let current = vars.get(name).unwrap_or(&V::Null);
        let id = self.heap.reference_for(current).map_err(|_| "reference variable")?;
        if !matches!(current, V::Reference(_)) {
            vars.insert(name.into(), V::Reference(id));
        }
        Ok(V::Reference(id))
    }

    pub(super) fn bind_reference_source(&mut self, f: &mut Frame, t: &Tokens, assigning: bool) -> R<V> {
        let mut t = t;
        while let [group] = t {
            if group.s() != "(" {
                break;
            }
            t = group.body();
        }
        if matches!(t, [token] if token.s() == "$GLOBALS") || mano_amiga::operator(t).is_some() {
            return Err("reference argument must be addressable".into());
        }
        if t.len() == 2 && s(t, 0) == "$GLOBALS" && s(t, 1) == "[" {
            let name = self.global_name(f, t[1].body())?;
            let value = self.globals.get(&name).map_or(V::Null, V::share);
            let cell = self.heap.reference_for(&value).map_err(|_| "global reference capacity")?;
            self.write_global_slot(f, name, V::Reference(cell))?;
            return Ok(V::Reference(cell));
        }
        if t.len() == 1 && s(t, 0) == "$this" {
            let object = self.read_variable(f, "$this")?;
            if !matches!(object, V::Object(_)) {
                return Err("unbound receiver".into());
            }
            let cell = self.heap.reference_for(&object).map_err(|_| "receiver reference")?;
            return Ok(V::Reference(cell));
        }
        if t.len() == 1 && s(t, 0).starts_with('$') && s(t, 0) != "$this" {
            let name = self.variable_name(f, &t[0], true)?;
            return self.bind_variable_reference(f, &name);
        }
        if t.len()>=3 && s(t,t.len()-2)=="::" {
            let receiver=self.target(f,&t[..t.len()-2])?;
            let name = self.static_field_name(f, &t[t.len() - 1])?;
            let class = self.static_class(&receiver)?;
            let owner = self.static_owner(f, &class, &name, false)?;
            return self.bind_static(f, &owner, &name);
        }
        if t.len() >= 3 && s(t, t.len() - 2) == "->" {
            let V::Object(id) = self.eval(f, &t[..t.len() - 2])? else {
                return Err("reference receiver".into());
            };
            let name = self.field_name(f, &t[t.len() - 1])?;
            if self.pending_lazy(id) && !self.has_backed_field(id, &name) {
                if let Some(reference) = self.magic_reference(id, &name)? {
                    return Ok(reference);
                }
            }
            let receiver = id;
            let id = self.lazy_property_access(id, &name)?;
            if !self.has_backed_field(id, &name) || !self.visible(id, &name, f) {
                if let Some(reference) = self.magic_reference(receiver, &name)? {
                    if let V::Reference(cell) = reference {
                        if self.visible(id, &name, f) && self.declared_field_contract(id, &name).is_some() {
                            let original = self.dynamic_return(reference.share())?;
                            let converted = self.checked_field_value(id, &name, original)?;
                            self.assign_tracked_reference(cell, &converted)?;
                        }
                        return Ok(reference);
                    }
                    let cell = self.heap.reference_for(&reference).map_err(|_| "magic return value")?;
                    return Ok(V::Reference(cell));
                }
            }
            let class = self.object_class(&V::Object(id))?;
            if object_map_contracts::rejects_dynamic_properties(&class) {
                return self.raise_error(format!("Cannot create dynamic property {class}::${name}"));
            }
            if let Some(reference) = self.check_field_reference(f,&class,id,&name)? {
                return Ok(reference);
            }
            if self.is_a(&class, "UnitEnum") {
                return self.raise_error(format!(
                    "Cannot indirectly modify readonly property {class}::${}",
                    name
                ));
            }
            if self.heap.property(id, name.as_bytes()).is_ok_and(|v| matches!(v, Some(V::Undefined)))
                && self.lazy_type(id, &name).is_some_and(|kind| !kind.starts_with('?') && !kind.split('|').any(|kind| kind == "null" || kind == "mixed"))
            {
                let display = anonymous_classes::display(&class).unwrap_or(&class);
                return self.raise_error(format!("Cannot access uninitialized non-nullable property {display}::${name} by reference"));
            }
            if !self.visible(id, &name, f) {
                return Err("property reference access".into());
            }
            if let Some(accessor) = self.accessor(f, id, &name, false)? {
                if accessor.ctx.returns_ref {
                    return self.run_accessor_result(id, &accessor, None, true);
                }
                return self.raise_error(format!("Indirect modification of {class}::${name} is not allowed"));
            }
            if self.heap.property(id,name.as_bytes()).is_ok_and(|value| matches!(value,Some(V::Undefined))) {
                self.heap.set_property(id,&bytes(&name)?,&V::Null).map_err(|_| "property reference initialization")?;
            }
            let cell = self.heap.reference_property_at(id,&bytes(&name)?,None).map_err(|_| "property cell")?;
            self.note_property_reference(id,&name,cell);
            return Ok(V::Reference(cell));
        }
        if let Some(location) = call_result_dimensions::location(t) {
            if let Some(reference) = location.bind_single(self, f)? {
                return Ok(reference);
            }
        }
        if t.len() > 1 && s(t, t.len() - 1) == "[" {
            let base = &t[..t.len() - 1];
            if let [operand] = base {
                let base = operand.s();
                if !base.starts_with('$') && base != "(" {
                    return self.raise_error("Cannot use temporary expression in write context".into());
                }
            }
            let input = self.reference_offset_base(f, base)?;
            return self.bind_offset_reference(f, base, t[t.len() - 1].body(), input);
        }
        if t.len() >= 2 && t.last().is_some_and(|token| token.s() == "(")
            && mano_amiga::operator(t).is_none()
            && !matches!(s(t, 0), "array" | "list" | "isset" | "empty" | "eval" | "exit" | "die")
        {
            let result = self.eval_reference(f, t)?;
            if matches!(result, V::Reference(_)) {
                return Ok(result);
            }
            self.temporary_reference_notice(f, assigning)?;
            let cell = self.heap.reference_for(&result).map_err(|_| "temporary reference")?;
            return Ok(V::Reference(cell));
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
    ) -> R<call_arguments::Arguments> {
        if t.is_empty() && matches!(target, V::Object(_) | V::Bytes(_)) {
            // Dispatch still resolves and validates the receiver.
            return Ok(call_arguments::Arguments::default());
        }
        let lexical = match target {
            V::Object(id) => self.objects.get(id).and_then(|class| self.lexical_private_method(&f.ctx, class, name)),
            _ => None,
        };
        if let Some(function) = lexical.as_deref() {
            return self.arguments_for(f, t, Some(function));
        }
        if let Some(target) = predicted {
            return self.arguments_for(f, t, Some(&target.fun));
        }
        let fun = if let (true, V::Object(id)) = (name.eq_ignore_ascii_case("__invoke"), target) {
            self.closures.get(id).cloned()
                .or_else(|| self.objects.get(id).and_then(|class| self.method(class, name)))
        } else {
            let class = self.object_class(target)?;
            if parts(t).any(|argument| matches!(s(argument, 0), "...") || s(argument, 1) == ":") {
                self.ensure(&class)?;
            }
            self.method(&class, name)
        };
        if fun.is_none() && parts(t).any(|argument| s(argument, 0) == "..." || s(argument, 1) == ":") {
            let class = self.object_class(target)?;
            let magic = if matches!(target, V::Object(_)) { "__call" } else { "__callStatic" };
            let reflection = matches!(class.as_str(), "ReflectionClass" | "ReflectionObject" | "ReflectionEnum") && name == "newInstance"
                || matches!(class.as_str(), "ReflectionFunction" | "ReflectionMethod") && name == "invoke";
            let closure_call = class.eq_ignore_ascii_case("Closure") && name.eq_ignore_ascii_case("call")
                || name.eq_ignore_ascii_case("__invoke")
                    && matches!(target, V::Object(id) if self.trampolines.contains_key(id)
                        || self.named_callbacks.get(id).is_some_and(|(_, name)| native_arguments::has_signature(name)));
            let native_constructor = name.eq_ignore_ascii_case("__construct")
                && (self.is_a(&class, "Throwable") || self.is_a(&class, "MultipleIterator"));
            if reflection || closure_call || native_constructor || self.method(&class, magic).is_some() {
                return self.bind_arguments(f, t, None, true);
            }
        }
        self.arguments_for(f, t, fun.as_deref())
    }

    pub(super) fn arguments_for(&mut self, f: &mut Frame, t: &Tokens, function: Option<&Function>) -> R<call_arguments::Arguments> {
        if let [variable] = t {
            let name = variable.s();
            if name.starts_with('$') && !variable_names::indirect(name)
                && !matches!(name, "$this" | "$GLOBALS")
                && function.is_some_and(|fun| fun.params.slots().first().is_some_and(|slot| slot.by_reference))
            {
                return Ok(vec![self.bind_variable_reference(f, name)?].into());
            }
        }
        if function.is_some_and(|fun| fun.params.has_ampersand())
            || parts(t).any(|arg| s(arg, 0) == "..." || s(arg, 1) == ":")
        {
            return self.bind_call_arguments(f, t, function);
        }
        let values = parts(t).map(|argument| self.eval(f, argument)).collect::<R<Vec<V>>>()?;
        Ok(values.into())
    }

    fn arguments(&mut self, f: &mut Frame, t: &Tokens) -> R<Vec<V>> {
        self.arguments_for(f, t, None).map(|arguments| arguments.values)
    }

    pub(super) fn eval(&mut self, f: &mut Frame, t: &Tokens) -> R<V> {
        if self.observes_collection && self.depth == self.explicit_collection_depth() {
            if let Some(result) = self.collection_expression(f, t) {
                return result;
            }
        }
        let result = self.access(f, t, Access::Read)?;
        self.dynamic_return(result)
    }
    pub(super) fn eval_reference(&mut self, f: &mut Frame, t: &Tokens) -> R<V> {
        self.access_result(f, t, Access::Read, true)
    }
    fn access(&mut self, f: &mut Frame, t: &Tokens, how: Access) -> R<V> {
        self.access_result(f, t, how, false)
    }
    fn access_result(&mut self, f: &mut Frame, t: &Tokens, how: Access, capture_return_reference: bool) -> R<V> {
        self.enter(t.len() + 1)?;
        let previous = t.first().and_then(|token| self.call_trace.location(f, token));
        let r = match t {
            [x] if x.s().starts_with('$') && !variable_names::indirect(x.s()) => {
                self.read_variable_mode(f, x.s(), how)
            }
            [x] if x.s().starts_with('\'') && x.binary().is_none() => literal(&x.s()[1..]),
            [x] if matches!(x.s().as_bytes(), [b'0'..=b'9']) => {
                Ok(V::Int(i64::from(x.s().as_bytes()[0] - b'0')))
            }
            [_, _, _] => {
                if how == Access::Read && !capture_return_reference {
                    if let Some(value) = self.try_integer_expression(f, t) {
                        self.depth -= 1;
                        self.call_trace.site = previous;
                        return Ok(value);
                    }
                }
                self.read_three_token_expression(f, t, how, capture_return_reference)
            }
            [x] if x.s() == "(" => self.rooted_eval(f, x.body(), &[]),
            _ => self.expression(f, t, how, capture_return_reference),
        };
        self.depth -= 1;
        if !t.is_empty() {
            self.call_trace.site = previous;
        }
        r
    }
    fn read_three_token_expression(&mut self, f: &mut Frame, t: &Tokens, how: Access, capture: bool) -> R<V> {
        match t {
            // Two simple operands have no precedence ambiguity. Evaluate
            // each normally so reads, references and work limits still apply.
            [lhs, op, rhs] if lhs.s().starts_with('$')
                && (rhs.s().starts_with('$') || matches!(rhs.s().as_bytes(), [b'0'..=b'9']))
                && matches!(op.s(), "+" | "-" | "*" | "/" | "%" | "<" | ">" | "<=" | ">=") => {
                self.eval(f, &t[..1]).and_then(|left| {
                    let right = self.eval(f, &t[2..])?;
                    if matches!(op.s(), "<" | ">" | "<=" | ">=")
                        && (matches!(&left, V::Object(_)) || matches!(&right, V::Object(_)))
                    {
                        return self.compare_unit_objects(f, op.s(), left, right);
                    }
                    self.binary_value(f,op.s(), &left, &right)
                })
            }
            _ => self.expression(f, t, how, capture),
        }
    }

    fn expression(&mut self, f: &mut Frame, t: &Tokens, how: Access, capture_return_reference: bool) -> R<V> {
        let first = at(t, 0)?.s();
        if first.eq_ignore_ascii_case("print") {
            let value = self.eval(f, &t[1..])?;
            self.emit_value(f, value)?;
            return Ok(V::Int(1));
        }
        if control::exit_name(first) && !control::exit_callable(&t[1..])
            && (t.len() == 1 || t.len() == 2 && s(t, 1) == "(")
        {
            return self.terminate(f, &t[1..]).map(|_| V::Null);
        }
        if first.eq_ignore_ascii_case("throw") {
            return self.throw_expression(f, &t[1..]);
        }
        let attribute_end = if first == "[" {
            t.iter().take_while(|token| token.s() == "[").count()
        } else { 0 };
        let callable = s(t, attribute_end);
        let callable_static = callable == "static";
        let callable_kind = s(t, attribute_end + usize::from(callable_static));
        if first == "clone" {
            let source = self.eval(f, &t[1..])?;
            let name = self.object_class(&source)?;
            let V::Object(id) = source else {
                return Err("non-object clone".into());
            };
            if name.eq_ignore_ascii_case("SensitiveParameterValue") {
                let value = self.sensitive_values.get(&id).ok_or("sensitive argument value")?.share();
                let object = self.reflect("SensitiveParameterValue", &[])?;
                return self.wrap_sensitive(object, &value);
            }
            return self.clone_lazy_object(id, &name);
        }
        if first == "!"
            && seek(t, "instanceof").is_ok()
            && t.iter().skip(1).all(|x| rank(x.s()) >= 14)
        {
            return Ok(V::Bool(!yes(&self.eval(f, &t[1..])?)?));
        }
        if matches!(first, "++" | "--") && t[1..].iter().all(|x| rank(x.s()) == 99) {
            if let Some(location) = call_result_dimensions::location(&t[1..]) {
                return location.increment(self, f, first == "++", true);
            }
            if let Some(result) = self.update_property_number(f, &t[1..], first == "++", true)? {
                return Ok(result);
            }
            let v = self.eval(f, &t[1..])?;
            self.check_variable_increment(f, &t[1..], &v, first == "++")?;
            let next = self.update_number(f, &v, first == "++")?;
            self.assign(f, &t[1..], next.share())?;
            return Ok(next);
        }
        if matches!(
            first,
            "require" | "require_once" | "include" | "include_once"
        ) {
            let name = self.eval(f, &t[1..])?;
            let name = self.cast_value(f, "string", name)?;
            if let V::Bytes(bytes) = &name {
                let path = std::str::from_utf8(bytes.as_bytes()).map_err(|_| "string encoding")?;
                return self.include_file(f, first, path);
            }
            return self.include_file(f, first, &string(&name)?);
        }
        if callable_kind == "fn" {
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
            for (k, v) in f.vars.iter() {
                if !callable_static || k != "$this" {
                    captures.insert(k.clone(), v.share());
                }
            }
            let mut ctx = f.ctx.clone();
            let arrow = attribute_end + usize::from(callable_static);
            ctx.returns_ref = s(t, arrow + 1) == "&";
            ctx.declaration_line = t.get(arrow).and_then(|token| self.call_trace.line_at(&f.ctx, token.pos));
            ctx.closure_container = super::closure_debug::lexical_owner(&f.ctx);
            ctx.function = qualify(&ctx.ns, "{closure}");
            ctx.method = ctx.function.clone();
            ctx.capture_order.clear();
            ctx.static_function = callable_static;
            ctx.method_closure = false;
            ctx.function_closure = false;
            ctx.property.clear();
            let attributes: Code = Rc::from(&t[..attribute_end]);
            ctx.deprecated = deprecation::declaration(&attributes, &ctx);
            ctx.doc_comment = t[..=attribute_end + usize::from(callable_static)].iter()
                .filter_map(|token| self.call_trace.doc_comment(&f.ctx, token.pos)).last();
            ctx.closing_line = t[n + 1..].last().and_then(T::source_line).or(ctx.declaration_line);
            return self.closure(Rc::new(Function {
                contract: None,
                ctx,
                captures,
                attributes,
                typed: seek(&t[..n], ":").is_ok(),
                result_contract: call_types::ResultContract::read(&t[seek(t, "(")?+1..n]).map(Rc::new),
                params: t[seek(t, "(")?].body_code().into(),
                body: Body::new(body.into()),
                visibility: "public".into(),
            }));
        }
        if callable_kind == "function" && t.last().is_some_and(|token| token.s() == "{")
            && !t[..t.len() - 1].iter().any(|token| token.s() == "{")
        {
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
            let v = if first == "@" {
                self.eval_suppressed(f, &t[1..])?
            } else {
                self.eval(f, &t[1..])?
            };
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
            if op == "**" && matches!(first, "+" | "-") {
                let value = self.eval(f, &t[1..])?;
                return self.unary_number(f, first, &value);
            }
            if op == "xor" {
                let left = yes(&self.eval(f, a)?)?;
                let right = yes(&self.eval(f, b)?)?;
                return Ok(V::Bool(left ^ right));
            }
            if op == "=" && first == "!" {
                return Ok(V::Bool(!yes(&self.eval(f, &t[1..])?)?));
            }
            if op == "=" && s(b,0)=="&" && (a.last().is_some_and(|v|v.s()=="[") || (a.len()>=3 && s(a,a.len()-2)=="::")) {
                let reference = self.bind_reference_source(f, &b[1..], true)?;
                if a.len() >= 3 && s(a, a.len() - 2) == "::" {
                    let receiver = self.target(f, &a[..a.len() - 2])?;
                    let field = self.static_field_name(f, &a[a.len() - 1])?;
                    let class = self.static_class(&receiver)?;
                    let owner = self.static_owner(f, &class, &field, false)?;
                    return self.write_static(f, &owner, &field, reference);
                }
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
                let reference = self.bind_reference_source(f, &b[1..], true)?;
                let name = self.variable_name(f, &a[0], true)?;
                let previous = if self.uses_global_slot(f, &name) {
                    let previous = self.replaced_value_finalizer(self.globals.get(&name))?;
                    self.write_global_slot(f, name, reference.share())?;
                    previous
                } else {
                    let previous = self.replaced_value_finalizer(f.vars.get(&name))?;
                    f.vars.insert(name, reference.share());
                    previous
                };
                self.finish_replacement(f, previous, std::slice::from_ref(&reference))?;
                return self.dynamic_return(reference);
            }
            if rank(op) == 1 && op != "??="
                && a.len() >= 3 && s(a, a.len() - 2) == "->"
            {
                return self.write_property_expression(f, &a[..a.len() - 2], &a[a.len() - 1], op, b);
            }
            if op == "=" && destructuring::pattern(a).is_some() {
                return self.destructure_expression(f, a, b);
            }
            if op == "=" {
                if let Some(location) = call_result_dimensions::location(a) {
                    return location.write(self, f, |request, frame| request.eval(frame, b));
                }
                let value = self.rooted_eval(f, b, &[])?;
                if a.len() >= 3 && s(a, a.len() - 2) == "::" {
                    let receiver = self.target(f, &a[..a.len() - 2])?;
                    let field = self.static_field_name(f, &a[a.len() - 1])?;
                    let class = self.static_class(&receiver)?;
                    let owner = self.static_owner(f, &class, &field, false)?;
                    return self.write_static(f, &owner, &field, value);
                }
                return self.assign_value(f, a, value.share()).map(|assigned| assigned.unwrap_or(value));
            }
            if rank(op) == 1 && op != "??=" {
                if let Some(location) = call_result_dimensions::location(a) {
                    return location.compound(self, f, op, b);
                }
            }
            if rank(op) == 1 && op != "??="
                && a.len() > 1 && a.last().is_some_and(|token| token.s() == "[" && token.body().is_empty())
            {
                return self.update_appended_value(f, a, op, b);
            }
            if op == "??=" {
                if let Some(value) = self.coalesce_location(f, a, b)? {
                    return Ok(value);
                }
            }
            let left = if matches!(op, "??" | "??=") {
                self.access(f, a, Access::Coalesce)?
            } else {
                self.rooted_eval(f, a, &[])?
            };
            match op {
                "??" | "??=" if !matches!(left, V::Null) => return Ok(left),
                "??" => return self.rooted_eval(f, b, &[]),
                "?" => {
                    let colon = seek(b, ":")?;
                    return if yes(&left)? {
                        if colon == 0 {
                            Ok(left)
                        } else {
                            self.rooted_eval(f, &b[..colon], &[])
                        }
                    } else {
                        self.rooted_eval(f, &b[colon + 1..], &[])
                    };
                }
                "&&" | "and" => return Ok(V::Bool(yes(&left)? && yes(&self.rooted_eval(f, b, &[])?)?)),
                "||" | "or" => return Ok(V::Bool(yes(&left)? || yes(&self.rooted_eval(f, b, &[])?)?)),
                "instanceof" => {
                    let target = self.target(f, b)?;
                    return Ok(V::Bool(
                        matches!(left, V::Object(_))
                            && self.is_a(&self.object_class(&left)?, &string(&target)?),
                    ));
                }
                _ => {}
            }
            let right = self.rooted_eval(f, b, std::slice::from_ref(&left))?;
            if matches!(op, "." | ".=") {
                let value = self.concat_values(f, left, right)?;
                if op == ".=" {
                    self.assign(f, a, value.share())?;
                }
                return Ok(value);
            }
            if rank(op) == 1 {
                let v = if op == "??=" {
                    right
                } else {
                    self.binary_value(f,op.trim_end_matches('='), &left, &right)?
                };
                self.assign(f, a, v.share())?;
                return Ok(v);
            }
            if matches!(op, "==" | "!=" | "<" | "<=" | ">" | ">=" | "<=>")
                && (matches!(left, V::Object(_)) || matches!(right, V::Object(_)))
            {
                return self.compare_unit_objects(f, op, left, right);
            }
            return self.binary_value(f,op, &left, &right);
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
                | "(integer)"
                | "(string)"
                | "@"
                | "-"
                | "+"
                | "(array)"
        ) {
            let v = if first == "@" {
                self.eval_suppressed(f, &t[1..])?
            } else {
                self.eval(f, &t[1..])?
            };
            return match first {
                "~" | "+" | "-" => self.unary_number(f, first, &v),
                "!" => Ok(V::Bool(!yes(&v)?)),
                cast if cast.starts_with('(') => self.cast_value(f,&cast[1..cast.len()-1],v),
                _ => Ok(v),
            };
        }
        if let Some((last, place)) = t.split_last() {
            if matches!(last.s(), "++" | "--") && place.iter().all(|x| rank(x.s()) == 99) {
                if let Some(location) = call_result_dimensions::location(place) {
                    return location.increment(self, f, last.s() == "++", false);
                }
                if let Some(result) = self.update_property_number(f, place, last.s() == "++", false)? {
                    return Ok(result);
                }
                let v = self.eval(f, place)?;
                self.check_variable_increment(f, place, &v, last.s() == "++")?;
                let next = self.update_number(f, &v, last.s() == "++")?;
                self.assign(f, place, next)?;
                return Ok(v);
            }
        }
        if t.len() == 6 && first.eq_ignore_ascii_case("parent") && s(t, 1) == "::"
            && s(t, 2).starts_with('$') && s(t, 3) == "::" && s(t, 5) == "("
        {
            let property = self.static_field_name(f, &t[2])?;
            let args = self.bind_arguments(f, t[5].body(), None, true)?;
            return self.parent_property_hook(f, &property, s(t, 4), args);
        }
        let mut i = 1;
        let class_start = if first == "new" {
            1 + t[1..].iter().take_while(|token| token.s() == "[").count()
        } else { 0 };
        let mut v = if first == "new" && s(t, class_start) == "class" {
            let n = seek(t, "{")?;
            let params = class_start + 1;
            let mut decl = t[class_start..n].to_vec();
            if s(t, params) == "(" {
                decl.remove(1);
            }
            let name = self.anonymous_class_name(f, &decl)?;
            let mut label = decl[0].clone();
            label.spelling = format!("\\{name}").into();
            decl.insert(1, label);
            if !self.known(&name) {
                self.declare(f, &decl, &t[n], &t[1..class_start])?;
                if let Some(class) = self.classes.get_mut(&name.to_ascii_lowercase()) {
                    class.attributes = super::reflection_attributes::Declaration::read(&t[1..class_start], &f.ctx)
                        .map(|declaration| declaration.in_class(&name));
                }
            }
            i = n + 1;
            // NEW allocates the receiver before evaluating constructor
            // arguments. Publish it only after argument evaluation succeeds.
            let obj = self.heap.object().map_err(|_| "object limit")?;
            let args = if s(t, params) == "(" {
                self.arguments(f, t[params].body())?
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
        } else if first == "[" || first.eq_ignore_ascii_case("array") && s(t, 1) == "(" {
            if first.eq_ignore_ascii_case("array") {
                i = 2
            }
            let mut a = self.array();
            for p in parts(t[i - 1].body()) {
                if s(p, 0) == "..." {
                    let src = self.eval(f, &p[1..])?;
                    self.spread_literal_array(f, &mut a, src)?;
                    continue;
                }
                if let Some(j) = p
                    .iter()
                    .position(|x| x.s() == "=>")
                    .filter(|&j| !p[..j].iter().any(|x| x.s() == "fn"))
                {
                    let value = self.eval(f,&p[..j])?;
                    let k = self.array_key(f,&value)?;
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
                    self.append_literal_array(&mut a, val)?;
                }
            }
            if self.observes_collection && super::evaluation::literal_table::entries_are_literal(t[i - 1].body(), 0) {
                a.mark_literal_table();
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
        } else if first == "$GLOBALS" && s(t, 1) == "[" {
            let name = self.global_name(f, t[1].body())?;
            i = 2;
            self.read_global_slot(f, &name, how)?
        } else if first.starts_with('$') {
            let name = self.variable_name(f, &t[0], false)?;
            self.read_variable_mode(f, &name, how)?
        } else if matches!(first.as_bytes(), [b'0'..=b'9', ..] | [b'.', b'0'..=b'9', ..]) {
            crate::compiler::number_literal::read(first.as_bytes()).ok_or("invalid numeric literal")?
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
                let mut variable_class = s(t, start).starts_with('$');
                let plain_end = i;
                loop {
                    match s(t, i) {
                        "[" if variable_class => i += 1,
                        "->" | "?->" if variable_class => {
                            at(t, i + 1)?;
                            i += 2;
                        }
                        "::" if s(t, i + 1).starts_with('$') => {
                            variable_class = true;
                            i += 2;
                        }
                        _ => break,
                    }
                }
                let class = if i == plain_end {
                    self.construction_target(f, names)?
                } else {
                    self.eval(f, &t[start..i])?
                };
                if !matches!(class, V::Object(_) | V::Bytes(_)) {
                    return self.raise_error("Class name must be a valid object or a string".into());
                }
                let name = self.object_class(&class)?;
                if s(t, i) == "(" {
                    let params = t[i].body();
                    i += 1;
                    self.new_object_evaluating(&name, |request| {
                        request.method_arguments(f, &class, "__construct", params, None)
                    })?
                } else {
                    self.new_object_bound(&name, call_arguments::Arguments::default())?
                }
            } else if s(t, i) == "::" {
                if f.ctx.class.is_empty() && s(t, i + 1).eq_ignore_ascii_case("class")
                    && ["self", "parent", "static"].iter().any(|scope| name.eq_ignore_ascii_case(scope))
                {
                    return self.raise_error(format!("Cannot use \"{}\" in the global scope", name.to_ascii_lowercase()));
                }
                self.target(f, names)?
            } else if s(t, i) == "(" {
                let arg = t[i].body();
                i += 1;
                match short {
                    _ if name.eq_ignore_ascii_case("eval") => self.evaluate_source(f, arg, &t[start])?,
                    "array_walk" if s(arg, 0) != "..." => {
                        let fields: Vec<_> = parts(arg).collect();
                        if !(2..=3).contains(&fields.len()) {
                            return Err("array_walk arguments".into());
                        }
                        let input = self.eval(f, fields[0])?;
                        let callback = self.eval(f, fields[1])?;
                        let extra = fields.get(2).map(|t| self.eval(f, t)).transpose()?;
                        let by_ref = self.callback_function(&callback)?.is_some_and(|function| {
                            function.params.slots().first().is_some_and(|slot| slot.by_reference)
                        });
                        if let V::Object(object) = input {
                            if self.resource(&V::Object(object)).is_none() {
                                return self.walk_object_properties(object, &callback, extra.as_ref(), by_ref);
                            }
                        }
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
                            self.closure_from_function(fun.clone())?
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
                                .insert(id, (f.ctx.clone(), if control::exit_name(short) { "exit" } else { short }.into()));
                            V::Object(id)
                        }
                    }
                    word if array_cursor::mutable_array_builtin(word) && self.function_at(&f.ctx, short).is_none() => {
                        let args = self.mutable_array_arguments(f, arg)?;
                        self.call_array_cursor(short, args.values)?
                    }
                    "array_shift" | "array_pop" | "array_unshift"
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
                        let mut args = self.arguments(f, arg)?;
                        let op = super::super::Sequence::named(short.as_bytes())
                            .ok_or("array operation")?;
                        if !op.accepts(args.len()) {
                            return Err("array argument count".into());
                        }
                        if op == super::super::Sequence::Splice {
                            if let Some(value @ V::Object(_)) = args.get_mut(3) {
                                if self.resource(value).is_none() {
                                    *value = self.cast_value(f, "array", value.share())?;
                                }
                            }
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
                        if target.len() == 1 {
                            f.live.sequence(s(target, 0), op, &args)?;
                        }
                        value
                    }
                    "similar_text" if self.function_at(&f.ctx, short).is_none() => {
                        self.similar_text_arguments(f, arg)?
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
                    "array_multisort" if self.function_at(&f.ctx, name).is_none() => {
                        self.array_multisort_expression(f, arg)?
                    }
                    sort if super::array_sort::is_sort(sort) && self.function_at(&f.ctx, name).is_none() => {
                        self.sort_array_expression(f, sort, arg)?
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
                    "is_callable" if parts(arg).count() == 3 && self.function_at(&f.ctx, name).is_none() => {
                        self.callable_with_name(f, arg)?
                    }
                    "settype" if self.function_at(&f.ctx,short).is_none() => self.set_type(f,arg)?,
                    "call_user_func" if self.function_at(&f.ctx, name).is_none() => {
                        self.callback_expression(f, arg, t[start].source_line())?
                    }
                    word if word.eq_ignore_ascii_case("assert")
                        && self.function_at(&f.ctx, name).is_none() =>
                    {
                        self.assert_expression(f, arg)?
                    }
                    _ => {
                        let function = self.function_at(&f.ctx, short);
                        if function.is_none() && super::native_arguments::has_signature(short)
                            && parts(arg).any(|part| s(part, 0) == "..." || s(part, 1) == ":")
                        {
                            let args = self.bind_arguments(f, arg, None, true)?;
                            self.invoke_named_native(f, short, args, t[start].source_line())?
                        } else {
                            let args = if self.tracks_scoped_roots()
                                && self.depth == self.explicit_collection_depth() + 1
                                && function.as_ref().is_none_or(|fun| !fun.params.has_ampersand())
                                && !parts(arg).any(|part| s(part, 0) == "..." || s(part, 1) == ":")
                            {
                                let mut values = Vec::new();
                                for argument in parts(arg) {
                                    let value = self.rooted_eval(f, argument, &values)?;
                                    values.push(value);
                                }
                                values.into()
                            } else {
                                self.arguments_for(f, arg, function.as_deref())?
                            };
                            if let Some(function) = function {
                                let reference = capture_return_reference && i == t.len();
                                if self.tracks_scoped_roots() && self.depth == self.explicit_collection_depth() + 1 {
                                    self.call_rooted_function(f, function, args, reference)?
                                } else {
                                    self.call_bound(function, "", None, args, reference)?
                                }
                            } else {
                                self.named_at(f, short, args.values, t[start].source_line(), capture_return_reference && i == t.len())?
                            }
                        }
                    }
                }
            } else {
                match short {
                    "__COMPILER_HALT_OFFSET__" if name.trim_start_matches('\\') == "__COMPILER_HALT_OFFSET__" => {
                        self.halt_constant(f)?
                    }
                    "LC_CTYPE" => V::Int(0),
                    "LC_NUMERIC" => V::Int(1),
                    "LC_TIME" => V::Int(2),
                    "LC_COLLATE" => V::Int(3),
                    "LC_MONETARY" => V::Int(4),
                    "LC_MESSAGES" => V::Int(5),
                    "LC_ALL" => V::Int(6),
                    "ARRAY_FILTER_USE_BOTH" => V::Int(1),
                    "ARRAY_FILTER_USE_KEY" => V::Int(2),
                    "SORT_REGULAR" => V::Int(0),
                    "SORT_NUMERIC" => V::Int(1),
                    "SORT_STRING" => V::Int(2),
                    "SORT_DESC" => V::Int(3),
                    "SORT_ASC" => V::Int(4),
                    "SORT_FLAG_CASE" => V::Int(8),
                    "STR_PAD_LEFT" => V::Int(0),
                    "STR_PAD_RIGHT" => V::Int(1),
                    "STR_PAD_BOTH" => V::Int(2),
                    "EXTR_SKIP" => V::Int(1),
                    "EXTR_OVERWRITE" => V::Int(0),
                    "PHP_OS" | "PHP_OS_FAMILY" if cfg!(target_os = "linux") => text("Linux")?,
                    "GLOB_ONLYDIR" => V::Int(8192),
                    "ENT_QUOTES" => V::Int(3),
                    "ENT_SUBSTITUTE" => V::Int(8),
                    "T_CLASS" => V::Int(336),
                    "DEBUG_BACKTRACE_PROVIDE_OBJECT" => V::Int(1),
                    "DEBUG_BACKTRACE_IGNORE_ARGS" => V::Int(2),
                    _ if super::json_values::option(short).is_some() => V::Int(super::json_values::option(short).unwrap_or_default()),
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
                    "__LINE__" => V::Int(i64::from(self.call_trace.current_line())),
                    "__FILE__" => text(f.ctx.file.to_str().ok_or("filename")?)?,
                    "__DIR__" => text(
                        f.ctx
                            .file
                            .parent()
                            .and_then(Path::to_str)
                            .ok_or("directory")?,
                    )?,
                    _ => self.resolve_global_constant(f, name)?,
                }
            }
        };
        while i < t.len() {
            if matches!(v, V::Reference(_)) {
                v = self.dynamic_return(v)?;
            }
            if how != Access::Read && matches!(v, V::Null | V::Undefined) {
                return Ok(V::Null);
            }
            match t[i].s() {
                "[" => {
                    if t[i].body().is_empty() {
                        return self.raise_error("Cannot use [] for reading".into());
                    }
                    let k = self.eval(f, t[i].body())?;
                    if matches!(v, V::Object(_)) && !self.resolving_constants.is_empty() {
                        return self.raise_error("Cannot use [] on objects in constant expression".into());
                    }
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
                        v = self.read_offset(f, &v, &k, how)?;
                    }
                    i += 1;
                }
                "(" => {
                    if t[i].body().len() == 1 && s(t[i].body(), 0) == "..." {
                        v = self.dispatch(f, &text("Closure")?, "fromCallable", vec![v])?;
                        i += 1;
                        continue;
                    }
                    let capture = capture_return_reference && i + 1 == t.len();
                    let closure = match &v {
                        V::Object(id) => self.closures.get(id).cloned(),
                        _ => None,
                    };
                    if let Some(function) = closure {
                        let args = self.arguments_for(f, t[i].body(), Some(&function))?;
                        v = if self.tracks_scoped_roots() && self.depth == self.explicit_collection_depth() + 1 {
                            self.call_rooted_closure(f, &v, function, args, capture)?
                        } else {
                            self.call_bound(function, "", None, args, capture)?
                        };
                    } else {
                        let args = if matches!(v, V::Object(_)) {
                            self.method_arguments(f, &v, "__invoke", t[i].body(), None)?
                        } else {
                            let function = self.callback_function(&v)?;
                            if function.is_none() && self.is_mutable_array_callable(&v) {
                                self.mutable_array_arguments(f, t[i].body())?
                            } else {
                                self.arguments_for(f, t[i].body(), function.as_deref())?
                            }
                        };
                        v = self.invoke_bound(&v, args, capture)?;
                    }
                    i += 1;
                }
                "->" | "?->" | "::" => {
                    let stat = t[i].s() == "::";
                    if t[i].s() == "?->" && matches!(v, V::Null) {
                        return Ok(V::Null);
                    }
                    let x = at(t, i + 1)?;
                    i += 2;
                    if stat && x.s() == "{" && s(t, i) != "(" {
                        let class = self.static_class(&v)?;
                        if !class.eq_ignore_ascii_case(&f.ctx.class) || f.declared_constants.is_empty() {
                            self.ensure(&class)?;
                        }
                        let name = self.eval(f, x.body())?;
                        v = self.dynamic_class_constant(f, &class, name)?;
                        continue;
                    }
                    let dynamic;
                    let name = if (stat && s(t, i) != "(")
                        || (x.s() != "{" && !x.s().starts_with('$'))
                    {
                        x.s()
                    } else {
                        dynamic = if s(t, i) == "(" {
                            let value = if x.s() == "{" {
                                self.eval(f, x.body())?
                            } else {
                                let variable = self.variable_name(f, x, false)?;
                                self.read_variable(f, &variable)?
                            };
                            if !matches!(value, V::Bytes(_)) {
                                return self.raise_error("Method name must be a string".into());
                            }
                            string(&value)?
                        } else {
                            self.field_name(f, x)?
                        };
                        &dynamic
                    };
                    if !stat && s(t, i) == "(" && !matches!(v, V::Object(_)) {
                        let kind = match v {
                            V::Bool(true) => "true".into(),
                            V::Bool(false) => "false".into(),
                            _ => self.value_type(&v)?,
                        };
                        return self.raise_error(format!("Call to a member function {name}() on {kind}"));
                    }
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
                        v = self.dispatch_bound(f, &v, name, args, forward, site, predicted, x.source_line(), capture_return_reference && i == t.len())?;
                    } else if stat {
                        let c = self.static_class(&v)?;
                        v = if let Some(n) = self.spl_constant(&c, name) {
                            V::Int(n)
                        } else if let Some(flag) = super::contracts::native_date_constant(&c, name) {
                            V::Int(flag)
                        } else if let Some(flag) = multiple_iterator::flag(&c, name) {
                            V::Int(flag)
                        } else if let Some(flag) = super::reflection_attributes::class_flag(&c, name) {
                            V::Int(flag)
                        } else if c.eq_ignore_ascii_case("ReflectionAttribute")
                            && name == "IS_INSTANCEOF"
                        {
                            V::Int(2)
                        } else if c.eq_ignore_ascii_case("ArrayObject") && matches!(name, "STD_PROP_LIST" | "ARRAY_AS_PROPS") {
                            V::Int(if name == "STD_PROP_LIST" { 1 } else { 2 })
                        } else if c.eq_ignore_ascii_case("ReflectionClass") && name == "SKIP_DESTRUCTOR" {
                            V::Int(super::lazy_objects::SKIP_DESTRUCTOR)
                        } else if c.eq_ignore_ascii_case("ReflectionClass") && name == "SKIP_INITIALIZATION_ON_SERIALIZE" {
                            V::Int(super::lazy_objects::SKIP_SERIALIZE)
                        } else if name == "class" {
                            text(&c)?
                        } else if name.starts_with('$') {
                            let key = self.static_field_name(f, x)?;
                            match self.static_owner(f, &c, &key, false) {
                                Ok(id) => self.read_static(&id, &key, how == Access::Read)?,
                                Err(error) if how != Access::Read
                                    && (matches!(error.as_str(), "private static field" | "protected static field")
                                        || error.starts_with("unknown static ")) => V::Null,
                                Err(error) if error.starts_with("unknown static ") && variable_names::indirect(name) => {
                                    return self.raise_error(format!("Access to undeclared static property {c}::${key}"));
                                }
                                Err(error) => return Err(error),
                            }
                        } else if c.eq_ignore_ascii_case(&f.ctx.class)
                            && f.declared_constants.contains_key(name)
                        {
                            lookup(&f.declared_constants, name)
                        } else {
                            let id = match self.static_owner(f, &c, name, true) {
                                Err(error) if error.starts_with("unknown static ") => {
                                    let display = if matches!(first, "self" | "parent" | "static") { first } else { &c };
                                    return self.raise_error(format!("Undefined constant {display}::{name}"));
                                }
                                result => result?,
                            };
                            self.deprecated_constant(&id,name)?;
                            let spelling = if matches!(first, "self" | "parent" | "static") { first } else { &c };
                            self.class_constant_at(&id, name, Some(spelling))?
                        };
                    } else if let V::Object(obj) = v {
                        v = self.property(f, obj, name, how, i == t.len())?
                    } else {
                        if how == Access::Read {
                            let kind = match v {
                                V::Bool(true) => "true".into(),
                                V::Bool(false) => "false".into(),
                                _ => self.value_type(&v)?,
                            };
                            self.unit_warning(f, None, &format!("Attempt to read property \"{name}\" on {kind}"))?;
                        }
                        v = V::Null;

                    }
                }
                _ => return Err(format!("unexpected token {} after {first}", t[i].s())),
            }
        }
        Ok(v)
    }
}

pub(super) fn natural_order(mut a: &[u8], mut b: &[u8]) -> std::cmp::Ordering {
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
