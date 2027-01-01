//! Bind arguments in evaluation order. Name resolution and positional order
//! are checked before calling either a declaration or a native callable.
use super::*;

#[derive(Default)]
pub(super) struct Arguments {
    pub(super) values: Vec<V>,
    pub(super) named: Vec<(String, V)>,
}

impl From<Vec<V>> for Arguments {
    fn from(values: Vec<V>) -> Self {
        Self {
            values,
            named: Vec::new(),
        }
    }
}

pub(super) enum Destination {
    Positional(usize),
    Variadic(String),
}

pub(super) struct Binding {
    arguments: Arguments,
    positional: usize,
    ordered_names: bool,
    names: HashSet<String>,
    preserve_unbound_names: bool,
}

impl Binding {
    fn new() -> Self {
        Self {
            arguments: Arguments::default(),
            positional: 0,
            ordered_names: false,
            names: HashSet::new(),
            preserve_unbound_names: false,
        }
    }

    pub(super) fn suspended(preserve_unbound_names: bool) -> Self {
        Self { preserve_unbound_names, ..Self::new() }
    }

    pub(super) fn roots<'a>(&'a self, roots: &mut Vec<&'a V>) {
        roots.extend(&self.arguments.values);
        roots.extend(self.arguments.named.iter().map(|(_, value)| value));
    }

    pub(super) fn into_arguments(self) -> Arguments {
        self.arguments
    }

    pub(super) fn store(&mut self, place: Destination, value: V) {
        match place {
            Destination::Positional(index) => self.arguments.values[index] = value,
            Destination::Variadic(name) => self.arguments.named.push((name, value)),
        }
    }
}

impl Request {
    pub(super) fn function_at(&self, context: &Context, name: &str) -> Option<Rc<Function>> {
        if self.functions.is_empty() {
            return None;
        }
        let imported = context.imported_functions.get(name);
        let spelling = imported.map_or(name, String::as_str);
        if imported.is_none() && (!context.ns.is_empty() || name.starts_with('\\')) {
            let local = qualify(&context.ns, name).to_ascii_lowercase();
            if let Some(fun) = self.functions.get(&local) {
                return Some(fun.clone());
            }
        }
        self.functions
            .get(&spelling.trim_start_matches('\\').to_ascii_lowercase())
            .cloned()
    }

    pub(super) fn callback_function(&self, callback: &V) -> R<Option<Rc<Function>>> {
        match callback {
            V::Object(id) => Ok(self.closures.get(id).cloned().or_else(|| {
                self.objects
                    .get(id)
                    .and_then(|class| self.method(class, "__invoke"))
            })),
            V::Bytes(name) => {
                let name = std::str::from_utf8(name.as_bytes()).map_err(|_| "callback name")?;
                if let Some((class, method)) = name.rsplit_once("::") {
                    Ok(self.method(class.trim_start_matches('\\'), method))
                } else {
                    Ok(self
                        .functions
                        .get(&name.trim_start_matches('\\').to_ascii_lowercase())
                        .cloned())
                }
            }
            V::Array(pair) => {
                let target = pair.get(&Key::int(0)).ok_or("callback receiver")?;
                let method = string(pair.get(&Key::int(1)).ok_or("callback method")?)?;
                if method.eq_ignore_ascii_case("__invoke") && self.is_closure(target) {
                    return self.callback_function(target);
                }
                Ok(self.method(&self.object_class(target)?, &method))
            }
            _ => Ok(None),
        }
    }

    pub(super) fn bind_evaluated_arguments(
        &mut self,
        function: Option<&Function>,
        array: &V,
        preserve_unbound_names: bool,
    ) -> R<Arguments> {
        let mut binding = Binding::new();
        binding.preserve_unbound_names = preserve_unbound_names;
        for (name, value) in values(array)? {
            let (place, _) = self.next_argument(&mut binding, function, &name, function.is_none() && !preserve_unbound_names)?;
            binding.store(place, value);
        }
        Ok(binding.arguments)
    }

    pub(super) fn bind_forwarded_values(
        &mut self,
        callback: &V,
        arguments: Arguments,
    ) -> R<Arguments> {
        let function = self.callback_function(callback)?;
        if function.is_none() {
            return Ok(arguments);
        }
        let mut binding = Binding::new();
        for (index, value) in arguments.values.into_iter().enumerate() {
            let (place, _) = self.next_argument(&mut binding, function.as_deref(), &V::Int(index as i64), false)?;
            binding.store(place, value);
        }
        for (name, value) in arguments.named {
            let (place, _) = self.next_argument(&mut binding, function.as_deref(), &text(&name)?, false)?;
            binding.store(place, value);
        }
        Ok(binding.arguments)
    }

    pub(super) fn bind_callback_array(
        &mut self, callback: &V, function: Option<&Function>, array: &V, magic: bool,
    ) -> R<Arguments> {
        let preserve = function.is_none() && (magic || self.magic_callback(callback) || self.native_named_callback(callback));
        self.bind_evaluated_arguments(function, array, preserve)
    }

    fn magic_callback(&self, callback: &V) -> bool {
        if matches!(callback,V::Object(id) if self.trampolines.contains_key(id))
            || matches!(callback,V::Array(pair) if matches!(pair.get(&Key::int(0)),Some(V::Object(id)) if self.trampolines.contains_key(id)))
        {
            return true;
        }
        let target = match callback {
            V::Array(pair) => pair.get(&Key::int(0)),
            V::Object(_) => Some(callback),
            _ => None,
        };
        let (class, magic) = if let Some(target) = target {
            (self.object_class(target), if matches!(target, V::Object(_)) { "__call" } else { "__callStatic" })
        } else if let Ok(callable) = string(callback) {
            let Some((class, _)) = callable.rsplit_once("::") else { return false };
            (Ok(class.into()), "__callStatic")
        } else {
            return false;
        };
        class.ok().is_some_and(|class| self.method(&class, magic).is_some())
    }

    pub(super) fn forward_callback_arguments(&mut self, frame: &mut Frame, callback: &V, tokens: &Tokens) -> R<Arguments> {
        let function = self.callback_function(callback).unwrap_or(None);
        let mut binding = Binding::new();
        binding.preserve_unbound_names = function.is_none() && (self.magic_callback(callback) || self.native_named_callback(callback));
        for argument in parts(tokens) {
            if s(argument, 0) == "..." {
                let expanded = self.eval(frame, &argument[1..])?;
                for (key, value) in self.unpack_values(expanded, "argument")? {
                    let (target, _) = self.next_argument(&mut binding, function.as_deref(), &key, true)?;
                    binding.store(target, self.dynamic_return(value)?);
                }
                continue;
            }
            let (key, expression) = if s(argument, 1) == ":" {
                (text(s(argument, 0))?, &argument[2..])
            } else {
                (V::Int(binding.positional as i64), argument)
            };
            let (target, _) = self.next_argument(&mut binding, function.as_deref(), &key, false)?;
            binding.store(target, self.eval(frame, expression)?);
        }
        Ok(binding.arguments)
    }

    pub(super) fn bind_call_arguments(
        &mut self,
        frame: &mut Frame,
        tokens: &Tokens,
        function: Option<&Function>,
    ) -> R<Arguments> {
        self.bind_arguments(frame, tokens, function, false)
    }

    pub(super) fn bind_arguments(
        &mut self,
        frame: &mut Frame,
        tokens: &Tokens,
        function: Option<&Function>,
        preserve_unbound_names: bool,
    ) -> R<Arguments> {
        let mut binding = Binding::new();
        binding.preserve_unbound_names = preserve_unbound_names;
        for arg in parts(tokens) {
            if s(arg, 0) == "..." {
                let expression = &arg[1..];
                let source = self.eval(frame, expression)?;
                let addressable = expression.len() == 1
                    && s(expression, 0).starts_with('$')
                    && s(expression, 0) != "$this"
                    && matches!(source, V::Array(_));
                if let (true, V::Array(array)) = (addressable, &source) {
                    let mut copy = array.share();
                    let mut changed = false;
                    for (key, value) in self.unpack_values(source, "argument")? {
                        let (index, by_reference) =
                            self.next_argument(&mut binding, function, &key, true)?;
                        let value = if by_reference && !matches!(value, V::Reference(_)) {
                            let cell = self
                                .heap
                                .reference_for(&value)
                                .map_err(|_| "unpacked reference")?;
                            let reference = V::Reference(cell);
                            copy.set(super::key(&key)?, reference.share())
                                .map_err(|_| "unpacked element")?;
                            changed = true;
                            reference
                        } else {
                            value
                        };
                        binding.store(index, value);
                    }
                    if changed {
                        self.assign(frame, expression, V::Array(copy))?;
                    }
                } else {
                    let traversable = matches!(source, V::Object(_));
                    for (key, value) in self.unpack_values(source, "argument")? {
                        let (index, by_reference) = self.next_argument(&mut binding, function, &key, true)?;
                        if traversable && by_reference {
                            if let Some(function) = function {
                                let position = match &index {
                                    Destination::Positional(index) => *index + 1,
                                    Destination::Variadic(_) => binding.arguments.values.len().max(function.params.slots().len().saturating_sub(1)) + binding.arguments.named.len() + 1,
                                };
                                self.unit_warning(frame, arg.first().and_then(T::source_line), &format!(
                                    "Cannot pass by-reference argument {position} of {}() by unpacking a Traversable, passing by-value instead",
                                    self.call_trace.callable_display_name(&function.ctx),
                                ))?;
                            }
                        }
                        binding.store(index, value);
                    }
                }
                continue;
            }
            let (key, expression) = if s(arg, 1) == ":" {
                (text(s(arg, 0))?, &arg[2..])
            } else {
                (V::Int(binding.positional as i64), arg)
            };
            let (index, by_reference) = self.next_argument(&mut binding, function, &key, false)?;
            let value = if by_reference {
                match self.bind_argument(frame, expression) {
                    Err(error) if error == "reference argument must be addressable" => {
                        self.eval(frame, expression)?;
                        let callable = function.ok_or("reference parameter metadata")?;
                        return self.reference_argument_error(callable, &index, &binding);
                    }
                    result => result?,
                }
            } else {
                self.eval(frame, expression)?
            };
            binding.store(index, value);
        }
        Ok(binding.arguments)
    }

    pub(super) fn reference_argument_error<T>(
        &mut self, callable: &Function, destination: &Destination, binding: &Binding,
    ) -> R<T> {
        let slots = callable.params.slots();
        let position = match destination {
            Destination::Positional(index) => index + 1,
            Destination::Variadic(_) => binding.arguments.values.len() + binding.arguments.named.len() + 1,
        };
        let name = slots.get(position - 1).and_then(|slot| {
            if slot.variadic { None } else { slot.name }
        });
        let parameter = name.map_or_else(String::new, |name| format!(" ({})", callable.params[name].s()));
        let label = self.call_trace.callable_display_name(&callable.ctx);
        self.raise_error(format!("{label}(): Argument #{position}{parameter} could not be passed by reference"))
    }

    pub(super) fn next_argument(
        &mut self,
        binding: &mut Binding,
        function: Option<&Function>,
        key: &V,
        unpack: bool,
    ) -> R<(Destination, bool)> {
        let parameters = function.map(|function| &function.params);
        let index = match key {
            V::Int(_) => {
                if binding.ordered_names {
                    let error = if unpack {
                        "Cannot use positional argument after named argument during unpacking"
                    } else {
                        "Cannot use positional argument after named argument"
                    };
                    return self.raise_error(error.into());
                }
                let next = binding.positional;
                binding.positional += 1;
                next
            }
            V::Bytes(_) => {
                binding.ordered_names = true;
                let name = string(key)?;
                if !binding.names.insert(name.clone()) {
                    return self.raise_error(format!(
                        "Named parameter ${name} overwrites previous argument"
                    ));
                }
                if let Some(parameters) = parameters {
                    let index = parameters.slots().iter().position(|slot| {
                        !slot.variadic
                            && slot
                                .name
                                .is_some_and(|i| parameters[i].s().strip_prefix('$') == Some(&name))
                    });
                    let Some(index) = index else {
                        if let Some(slot) = parameters.slots().last().filter(|slot| slot.variadic) {
                            if binding.arguments.named.len() + binding.arguments.values.len()
                                >= 16384
                            {
                                return Err("argument limit".into());
                            }
                            return Ok((Destination::Variadic(name), slot.by_reference));
                        }
                        return self.raise_error(format!("Unknown named parameter ${name}"));
                    };
                    index
                } else if binding.preserve_unbound_names {
                    if binding.arguments.named.len() + binding.arguments.values.len() >= 16384 {
                        return Err("argument limit".into());
                    }
                    return Ok((Destination::Variadic(name), false));
                } else if unpack {
                    // Native routines without declaration metadata still observe
                    // the unpacking order. They receive their existing positional ABI.
                    let index = binding.positional;
                    binding.positional += 1;
                    index
                } else {
                    return self.raise_error(format!("Unknown named parameter ${name}"));
                }
            }
            _ => {
                return self.raise_error(
                    "Keys must be of type int|string during argument unpacking".into(),
                )
            }
        };
        if index >= 16384 {
            return Err("argument limit".into());
        }
        if binding.arguments.values.len() <= index {
            binding
                .arguments
                .values
                .resize_with(index + 1, || V::Undefined);
        } else if !matches!(binding.arguments.values[index], V::Undefined) {
            return self.raise_error(format!(
                "Named parameter ${} overwrites previous argument",
                string(key)?
            ));
        }
        let by_ref = parameters.is_some_and(|p| {
            p.slots()
                .get(index)
                .or_else(|| p.slots().last().filter(|s| s.variadic))
                .is_some_and(|slot| slot.by_reference)
        });
        Ok((Destination::Positional(index), by_ref))
    }
}
