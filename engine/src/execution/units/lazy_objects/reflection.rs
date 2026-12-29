use super::*;

impl Request {
    pub(in crate::execution::units) fn lazy_class_method(
        &mut self,
        class: &str,
        method: &str,
        args: &[V],
    ) -> Option<R<V>> {
        match method {
            "newLazyGhost" | "newLazyProxy" | "resetAsLazyGhost" | "resetAsLazyProxy" => {
                Some(self.allocate_lazy(class, method, args))
            }
            "initializeLazyObject"
            | "isUninitializedLazyObject"
            | "markLazyObjectAsInitialized"
            | "getLazyInitializer" => Some(self.inspect_lazy(class, method, args)),
            "newInstanceWithoutConstructor"
                if self
                    .classes
                    .get(&class.to_ascii_lowercase())
                    .is_some_and(|c| c.kind == "class" && !c.is_abstract) =>
            {
                Some((|| {
                    let object = self.reflect(class, &[])?;
                    self.init_fields(object, class)?;
                    Ok(V::Object(object))
                })())
            }
            _ => None,
        }
    }

    fn allocate_lazy(&mut self, class: &str, method: &str, args: &[V]) -> R<V> {
        let reset = method.starts_with("reset");
        let parameter = usize::from(reset);
        let kind = if method.ends_with("Proxy") {
            Kind::Proxy
        } else {
            Kind::Ghost
        };
        let options = match args.get(parameter + 1) {
            Some(V::Int(value)) => *value,
            None => 0,
            _ => return Err("lazy object options must be int".into()),
        };
        if options & !(SKIP_SERIALIZE | SKIP_DESTRUCTOR) != 0 {
            return self.native_exception(
                "ReflectionException",
                format!(
                    "ReflectionClass::{method}(): Argument #{} ($options) contains invalid flags",
                    parameter + 2
                ),
            );
        }
        if !reset && options & SKIP_DESTRUCTOR != 0 {
            return self.native_exception("ReflectionException", format!("ReflectionClass::{method}(): Argument #2 ($options) does not accept ReflectionClass::SKIP_DESTRUCTOR"));
        }
        let callback = args.get(parameter).ok_or("missing lazy initializer")?;
        if !self.callable(callback) {
            return self.native_exception(
                "TypeError",
                format!(
                    "ReflectionClass::{method}(): Argument #{} must be callable",
                    parameter + 1
                ),
            );
        }
        let actual = if let Some(V::Object(id)) = args.first().filter(|_| reset) {
            self.objects.get(id).cloned().ok_or("lazy object class")?
        } else {
            class.into()
        };
        let mut ancestor = actual.as_str();
        while !ancestor.is_empty() && !ancestor.eq_ignore_ascii_case("stdClass") {
            if let Some(class) = self.classes.get(&ancestor.to_ascii_lowercase()) {
                ancestor = &class.base;
                continue;
            }
            let reason = if actual.eq_ignore_ascii_case(ancestor) {
                format!("{actual} is internal")
            } else {
                format!("{actual} inherits internal class {ancestor}")
            };
            return self.raise_error(format!(
                "Cannot make instance of internal class lazy: {reason}"
            ));
        }
        if !actual.eq_ignore_ascii_case("stdClass")
            && !self
                .classes
                .get(&actual.to_ascii_lowercase())
                .is_some_and(|decl| decl.kind == "class" && !decl.is_abstract)
        {
            return self.native_exception(
                "ReflectionException",
                format!("Class {actual} is not instantiable"),
            );
        }
        let id = if reset {
            let Some(V::Object(id)) = args.first() else {
                return Err("expected object to reset".into());
            };
            let id = *id;
            if !self.is_a(&actual, class) {
                return self.native_exception("TypeError", format!("ReflectionClass::{method}(): Argument #1 ($object) must be of type {class}, {actual} given"));
            }
            if matches!(self.lazy_objects.get(&id), Some(State::Initializing)) {
                return self
                    .raise_error("Can not reset an object while it is being initialized".into());
            }
            if matches!(self.lazy_objects.get(&id), Some(State::Pending(_))) {
                return self
                    .native_exception("ReflectionException", "Object is already lazy".into());
            }
            if options & SKIP_DESTRUCTOR == 0
                && !self.lazy_objects.contains_key(&id)
                && self.method(&actual, "__destruct").is_some()
            {
                self.dispatch(&Frame::default(), &V::Object(id), "__destruct", vec![])?;
            }
            id
        } else {
            self.reflect(&actual, &[])?
        };
        let fields = self.lazy_fields(&actual);
        let owned = self
            .lazy_fields(class)
            .into_iter()
            .map(|(name, _, _)| name)
            .collect::<HashSet<_>>();
        let mut kept = HashSet::new();
        if reset {
            let old = self.raw_fields(id)?;
            self.restore_lazy_fields(id, &[])?;
            for (name, _, _) in &fields {
                if !owned.contains(name) {
                    self.store_raw(
                        id,
                        &bytes(name)?,
                        old.iter()
                            .find(|(key, _)| key.as_bytes() == name.as_bytes())
                            .map_or(&V::Undefined, |(_, value)| value),
                    )?;
                    kept.insert(name.clone());
                } else {
                    self.store_raw(id, &bytes(name)?, &V::Undefined)?;
                }
            }
        } else {
            for (key, _, _) in &fields {
                self.store_raw(id, &bytes(key)?, &V::Undefined)?;
            }
        }
        if !owned.is_empty() {
            self.lazy_objects.insert(
                id,
                State::Pending(Deferred {
                    kind,
                    callback: callback.share(),
                    options,
                    initialized: kept,
                }),
            );
        } else {
            self.lazy_objects.remove(&id);
        }
        Ok(if reset { V::Null } else { V::Object(id) })
    }

    fn lazy_receiver(&mut self, class: &str, args: &[V]) -> R<ObjectId> {
        let Some(V::Object(id)) = args.first() else {
            return Err("expected reflected object".into());
        };
        let actual = self.object_class(&V::Object(*id))?;
        if !self.is_a(&actual, class) {
            return self.native_exception(
                "ReflectionException",
                "Given object is not an instance of the class this method was called on".into(),
            );
        }
        Ok(*id)
    }

    fn inspect_lazy(&mut self, class: &str, method: &str, args: &[V]) -> R<V> {
        let id = self.lazy_receiver(class, args)?;
        match method {
            "isUninitializedLazyObject" => Ok(V::Bool(matches!(
                self.lazy_objects.get(&id),
                Some(State::Pending(_))
            ))),
            "getLazyInitializer" => Ok(match self.lazy_objects.get(&id) {
                Some(State::Pending(slot)) => slot.callback.share(),
                _ => V::Null,
            }),
            "initializeLazyObject" => Ok(V::Object(self.initialize_lazy(id)?)),
            "markLazyObjectAsInitialized" => {
                self.mark_lazy(id)?;
                Ok(V::Object(self.lazy_instance(id)))
            }
            _ => Err("unknown lazy operation".into()),
        }
    }
}
