use super::*;

impl Request {
    pub(in crate::execution::units) fn mangled_object_vars(
        &mut self,
        frame: &Frame,
        id: ObjectId,
        mangled: bool,
    ) -> R<V> {
        let id = if mangled {
            self.lazy_storage_without_initialization(id)?
        } else {
            self.initialize_lazy(id)?
        };
        let mut array = self.array();
        let names = Names(
            &self.objects,
            &self.classes,
            &self.object_maps,
            &self.lazy_objects,
            &self.array_objects,
            &self.streams,
        );
        use crate::execution::var_dump::RuntimeNames;
        for (key, value) in self
            .heap
            .comparison_fields(id)
            .map_err(|_| "object fields")?
            .1
        {
            if matches!(value, V::Undefined) {
                continue;
            }
            let field = std::str::from_utf8(key.as_bytes()).map_err(|_| "field encoding")?;
            let mapped = if mangled {
                match names.field_owner(id, key.as_bytes()) {
                    Some((owner, "private")) => format!("\0{owner}\0{field}"),
                    Some((_, "protected")) => format!("\0*\0{field}"),
                    _ => field.to_owned(),
                }
            } else if self.visible(id, field, frame) {
                field.to_owned()
            } else {
                continue;
            };
            array
                .set(Key::bytes(mapped.as_bytes()), value.share())
                .map_err(|_| "property count")?;
        }
        Ok(V::Array(array))
    }

    pub(in crate::execution::units) fn lazy_storage_without_initialization(&self, mut id: ObjectId) -> R<ObjectId> {
        for _ in 0..64 {
            let target = self.lazy_instance(id);
            if target == id {
                return Ok(id);
            }
            id = target;
        }
        Err("lazy proxy chain depth limit".into())
    }

    pub(in crate::execution::units) fn lazy_type(&self, id: ObjectId, name: &str) -> Option<&str> {
        let mut class = self.objects.get(&id)?.as_str();
        while let Some(decl) = self.classes.get(&class.to_ascii_lowercase()) {
            if decl.fields.contains_key(name) {
                return decl.field_types.get(name).map(String::as_str);
            }
            class = &decl.base;
        }
        None
    }

    pub(in crate::execution::units) fn lazy_property_method(
        &mut self,
        id: ObjectId,
        property_owner: &str,
        field: &str,
        method: &str,
        args: &[V],
    ) -> Option<R<V>> {
        match method {
            "isLazy"
            | "skipLazyInitialization"
            | "setRawValueWithoutLazyInitialization"
            | "isInitialized"
            | "getRawValue"
            | "setRawValue" => {
                Some(self.lazy_property_operation(id, property_owner, field, method, args))
            }
            _ => None,
        }
    }

    fn lazy_property_operation(
        &mut self,
        id: ObjectId,
        property_owner: &str,
        field: &str,
        method: &str,
        args: &[V],
    ) -> R<V> {
        let storage = self.lazy_storage_without_initialization(id)?;
        let class = self.object_class(&V::Object(id))?;
        let owner = self.reflected_property_owner(property_owner, field);
        let kind = match owner {
            Some(owner) if owner.statics.contains_key(field) => Some("static"),
            Some(owner) if !owner.fields.contains_key(field) => Some("virtual"),
            Some(_) => None,
            None => Some("dynamic"),
        };
        let pending = kind.is_none()
            && matches!(self.lazy_objects.get(&storage), Some(State::Pending(d)) if !d.initialized.contains(field));
        if method == "isLazy" {
            return Ok(V::Bool(pending));
        }
        if method == "isInitialized" {
            let id = self.lazy_instance(id);
            return Ok(V::Bool(
                !pending
                    && self
                        .heap
                        .property(id, field.as_bytes())
                        .map_err(|_| "raw property")?
                        .is_some_and(|v| !matches!(v, V::Undefined)),
            ));
        }
        let skip = matches!(
            method,
            "skipLazyInitialization" | "setRawValueWithoutLazyInitialization"
        );
        if skip {
            if let Some(kind) = kind {
                return self.native_exception(
                    "ReflectionException",
                    format!("Can not use {method} on {kind} property {property_owner}::${field}"),
                );
            }
        }
        let target = if skip {
            storage
        } else {
            self.initialize_lazy(id)?
        };
        match method {
            "getRawValue" => Ok(self
                .heap
                .property(target, field.as_bytes())
                .map_err(|_| "raw property")?
                .map_or(V::Null, V::share)),
            "skipLazyInitialization" if !pending => Ok(V::Null),
            _ => {
                let value = if method == "skipLazyInitialization" {
                    let Some((_, value, ty)) = self
                        .lazy_fields(&class)
                        .into_iter()
                        .find(|item| item.0 == field)
                    else {
                        return Err("unknown lazy property".into());
                    };
                    if ty.is_some() && self.lazy_has_no_default(&class, field) {
                        V::Undefined
                    } else {
                        value
                    }
                } else {
                    args.get(1).ok_or("missing raw property value")?.share()
                };
                let value = self.checked_field_value(target, field, value)?;
                self.store_raw(target, &bytes(field)?, &value)?;
                if let Some(State::Pending(slot)) = self.lazy_objects.get_mut(&storage) {
                    slot.initialized.insert(field.into());
                    let count = slot.initialized.len();
                    if count >= self.lazy_fields(&class).len() {
                        self.lazy_objects.remove(&storage);
                    }
                }
                Ok(V::Null)
            }
        }
    }
}
