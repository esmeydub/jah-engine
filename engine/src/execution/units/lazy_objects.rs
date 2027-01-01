//! Lazy allocation, initialization and proxy ownership for the unit runtime.
use super::*;
mod properties;
mod reflection;


use crate::ByteString;

pub(super) const SKIP_SERIALIZE: i64 = 8;
pub(super) const SKIP_DESTRUCTOR: i64 = 16;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Kind {
    Ghost,
    Proxy,
}
pub(super) struct Deferred {
    kind: Kind,
    callback: V,
    options: i64,
    initialized: HashSet<String>,
}
impl Clone for Deferred {
    fn clone(&self) -> Self {
        Self {
            kind: self.kind,
            callback: self.callback.share(),
            options: self.options,
            initialized: self.initialized.clone(),
        }
    }
}
pub(super) enum State {
    Pending(Deferred),
    Initializing,
    Proxy(V),
}

impl State {
    pub(super) fn label(&self) -> Option<&'static [u8]> {
        match self {
            Self::Pending(d) => Some(if d.kind == Kind::Ghost {
                b"lazy ghost "
            } else {
                b"lazy proxy "
            }),
            Self::Proxy(_) => Some(b"lazy proxy "),
            Self::Initializing => None,
        }
    }
    pub(super) fn instance(&self) -> Option<&V> {
        match self {
            Self::Proxy(v) => Some(v),
            _ => None,
        }
    }
    pub(super) fn ownership(&self) -> Option<&V> {
        match self {
            Self::Pending(d) => Some(&d.callback),
            Self::Proxy(v) => Some(v),
            Self::Initializing => None,
        }
    }
}

impl Request {
    pub(super) fn native_exception<T>(&mut self, class: &str, message: String) -> R<T> {
        self.thrown = Some(self.new_object(class, vec![text(&message)?])?);
        Err(message)
    }

    pub(super) fn lazy_fields(&self, class: &str) -> Vec<(String, V, Option<String>)> {
        let mut chain = Vec::new();
        let mut name = class;
        while let Some(decl) = self.classes.get(&name.to_ascii_lowercase()) {
            chain.push(decl);
            name = &decl.base;
        }
        let mut fields: Vec<(String, V, Option<String>)> = Vec::new();
        for decl in chain.into_iter().rev() {
            for key in &decl.field_order {
                let entry = (
                    key.clone(),
                    decl.fields[key].share(),
                    decl.field_types.get(key).cloned(),
                );
                if let Some(previous) = fields.iter_mut().find(|field| field.0 == *key) {
                    *previous = entry;
                } else {
                    fields.push(entry);
                }
            }
        }
        fields
    }

    fn raw_fields(&self, object: ObjectId) -> R<Vec<(ByteString, V)>> {
        Ok(self
            .heap
            .comparison_fields(object)
            .map_err(|_| "lazy fields")?
            .1
            .iter()
            .map(|(key, value)| (key.share(), value.share()))
            .collect())
    }

    fn store_raw(&mut self, object: ObjectId, name: &ByteString, value: &V) -> R<()> {
        if let V::Reference(cell) = value {
            self.heap
                .bind_property(object, name, *cell)
                .map_err(|_| "lazy reference")?;
        } else {
            self.heap
                .set_property(object, name, value)
                .map_err(|_| "lazy property")?;
        }
        Ok(())
    }

    fn restore_lazy_fields(&mut self, object: ObjectId, fields: &[(ByteString, V)]) -> R<()> {
        for (key, _) in self.raw_fields(object)? {
            self.heap
                .unset_property(object, key.as_bytes())
                .map_err(|_| "lazy property reset")?;
        }
        for (key, value) in fields {
            self.store_raw(object, key, value)?;
        }
        Ok(())
    }

    fn add_lazy_defaults(
        &mut self,
        object: ObjectId,
        class: &str,
        initialized: &HashSet<String>,
    ) -> R<()> {
        for (key, value, ty) in self.lazy_fields(class) {
            if initialized.contains(&key) {
                continue;
            }
            let value = if ty.is_some()
                && matches!(value, V::Null)
                && self.lazy_has_no_default(class, &key)
            {
                V::Undefined
            } else {
                value
            };
            self.store_raw(object, &bytes(&key)?, &value)?;
        }
        Ok(())
    }

    pub(super) fn lazy_has_no_default(&self, class: &str, key: &str) -> bool {
        let mut class = class;
        while let Some(decl) = self.classes.get(&class.to_ascii_lowercase()) {
            if decl.fields.contains_key(key) {
                return decl.no_field_default.contains(key);
            }
            class = &decl.base;
        }
        false
    }

    fn mark_lazy(&mut self, id: ObjectId) -> R<()> {
        if let Some(State::Pending(slot)) = self.lazy_objects.get(&id) {
            let initialized = slot.initialized.clone();
            let class = self.object_class(&V::Object(id))?;
            self.add_lazy_defaults(id, &class, &initialized)?;
            self.lazy_objects.remove(&id);
        }
        Ok(())
    }

    pub(super) fn lazy_instance(&self, id: ObjectId) -> ObjectId {
        match self.lazy_objects.get(&id).and_then(State::instance) {
            Some(V::Object(real)) => *real,
            _ => id,
        }
    }

    pub(super) fn lazy_property_access(&mut self, id: ObjectId, field: &str) -> R<ObjectId> {
        if matches!(self.lazy_objects.get(&id), Some(State::Pending(slot)) if slot.initialized.contains(field))
        {
            return Ok(id);
        }
        self.initialize_lazy(id)
    }

    pub(super) fn initialize_lazy(&mut self, id: ObjectId) -> R<ObjectId> {
        let Some(State::Pending(slot)) = self.lazy_objects.get(&id) else {
            let real = self.lazy_instance(id);
            if real != id {
                return self.initialize_lazy(real);
            }
            return Ok(id);
        };
        let slot = slot.clone();
        let class = self.object_class(&V::Object(id))?;
        let snapshot = self.raw_fields(id)?;
        self.lazy_objects.insert(id, State::Initializing);
        let result = (|| {
            if slot.kind == Kind::Ghost {
                self.add_lazy_defaults(id, &class, &slot.initialized)?;
            }
            let result = self.invoke(&slot.callback, vec![V::Object(id)])?;
            if slot.kind == Kind::Ghost {
                if matches!(result, V::Null) {
                    return Ok(id);
                }
                return self.native_exception(
                    "TypeError",
                    "Lazy object initializer must return NULL or no value".into(),
                );
            }
            let V::Object(real) = result else {
                return self.native_exception("TypeError", format!("Lazy proxy factory must return an instance of a class compatible with {class}, {} returned", result.kind()));
            };
            if real == id || self.lazy_objects.contains_key(&real) {
                return self.raise_error("Lazy proxy factory must return a non-lazy object".into());
            }
            let real_class = self.object_class(&V::Object(real))?;
            if !self.compatible_proxy_class(&class, &real_class) {
                return self.native_exception("TypeError", format!("The real instance class {real_class} is not compatible with the proxy class {class}. The proxy must be a instance of the same class as the real instance, or a sub-class with no additional properties, and no overrides of the __destructor or __clone methods."));
            }
            Ok(real)
        })();
        match result {
            Ok(real) => {
                self.lazy_objects.remove(&id);
                if real != id {
                    self.lazy_objects.insert(id, State::Proxy(V::Object(real)));
                }
                Ok(real)
            }
            Err(error) => {
                self.lazy_objects.insert(id, State::Pending(slot.clone()));
                if slot.kind == Kind::Ghost {
                    self.restore_lazy_fields(id, &snapshot)?;
                }
                Err(error)
            }
        }
    }

    fn compatible_proxy_class(&self, proxy: &str, real: &str) -> bool {
        if proxy.eq_ignore_ascii_case(real) {
            return true;
        }
        if !self.is_a(proxy, real) {
            return false;
        }
        let actual = self.lazy_fields(real);
        if self
            .lazy_fields(proxy)
            .iter()
            .any(|(name, _, _)| !actual.iter().any(|entry| entry.0 == *name))
        {
            return false;
        }
        let mut current = proxy;
        while !current.eq_ignore_ascii_case(real) {
            let Some(class) = self.classes.get(&current.to_ascii_lowercase()) else {
                return false;
            };
            if class.methods.contains_key("__destruct") || class.methods.contains_key("__clone") {
                return false;
            }
            current = &class.base;
        }
        true
    }

    pub(super) fn pending_lazy(&self, object: ObjectId) -> bool {
        matches!(self.lazy_objects.get(&object), Some(State::Pending(_)))
    }

    pub(super) fn clone_lazy_object(&mut self, source: ObjectId, class: &str) -> R<V> {
        let real = self.initialize_lazy(source)?;
        let clone = self.heap.shallow_clone(real).map_err(|_| "clone heap")?;
        let real_class = self.object_class(&V::Object(real))?;
        self.objects.insert(clone, real_class.clone());
        self.inherit_cloned_property_references(clone)?;
        if let Some(function) = self.closures.get(&real).cloned() {
            self.closures.insert(clone, function);
        }
        if let Some(callback) = self.named_callbacks.get(&real).cloned() {
            self.named_callbacks.insert(clone, callback);
        }
        if let Some(store) = self.object_maps.get(&real) {
            self.work = self.work.checked_sub(store.len()).ok_or("object map clone work limit")?;
            self.object_maps.insert(clone, store.duplicate()?);
        }
        if let Some(time) = self.dates.get(&real).copied() {
            self.dates.insert(clone, time);
        }
        if let Some(fun) = self.method(&real_class, "__clone") {
            self.clone_writes.insert(clone, HashSet::new());
            let result = self.call(fun, &real_class, Some(clone), vec![]);
            self.clone_writes.remove(&clone);
            result?;
        }
        if real == source {
            return Ok(V::Object(clone));
        }
        let wrapper = self.reflect(class, &[])?;
        self.lazy_objects
            .insert(wrapper, State::Proxy(V::Object(clone)));
        Ok(V::Object(wrapper))
    }

    pub(super) fn object_debug_info(&mut self, value: &V) -> R<Option<(ObjectId, PhpArray)>> {
        let V::Object(id) = value else {
            return Ok(None);
        };
        if self.streams.contains_key(id) {
            return Ok(None);
        }
        let class = self.object_class(value)?;
        let Some(method) = self.method(&class, "__debugInfo") else {
            return Ok(None);
        };
        if !self.debug_active.insert(*id) {
            return Ok(None);
        }
        let output = self.call(method, &class, Some(*id), vec![]);
        self.debug_active.remove(id);
        match output? {
            V::Null => Ok(Some((*id, self.array()))),
            V::Array(array) => Ok(Some((*id, array))),
            _ => self.native_exception("TypeError", "__debugInfo() must return an array".into()),
        }
    }

    pub(super) fn lazy_serialize_skip(&self, id: ObjectId) -> bool {
        matches!(self.lazy_objects.get(&id), Some(State::Pending(slot)) if slot.options & SKIP_SERIALIZE != 0)
    }
}
