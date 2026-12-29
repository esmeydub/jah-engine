//! ArrayIterator over an object keeps its backing property cells live.
use super::*;

impl Request {
    pub(super) fn has_object_iterator(&self, iterator: ObjectId) -> bool {
        self.iterators.contains_key(&iterator)
            && self.array_objects.get(&iterator).is_some_and(|storage| matches!(storage.value, V::Object(_)))
    }

    pub(super) fn init_object_iterator(&mut self, iterator: ObjectId, args: &[V]) -> R<()> {
        self.init_array_object(iterator, args)?;
        self.iterators.insert(iterator, (Vec::new(), 0));
        self.object_iterator_rewind(iterator)
    }

    fn object_iterator_backing(&self, iterator: ObjectId) -> R<ObjectId> {
        match self.array_objects.get(&iterator).map(|storage| &storage.value) {
            Some(V::Object(object)) => Ok(*object),
            _ => Err("object iterator storage".into()),
        }
    }

    fn object_iterator_rewind(&mut self, iterator: ObjectId) -> R<()> {
        let object = self.object_iterator_backing(iterator)?;
        let object = self.initialize_lazy(object)?;
        let scope = Frame::default();
        let fields = self.heap.comparison_fields(object).map_err(|_| "iterator fields")?.1;
        self.work = self.work.checked_sub(fields.len()).ok_or("iterator field work")?;
        let mut keys = Vec::new();
        for (name, value) in fields {
            if matches!(value, V::Undefined) { continue; }
            let field = std::str::from_utf8(name.as_bytes()).map_err(|_| "iterator field name")?;
            if self.visible(object, field, &scope) {
                keys.push((V::Bytes(name.share()), V::Null));
            }
        }
        self.iterators.insert(iterator, (keys, 0));
        Ok(())
    }

    pub(super) fn object_iterator_current(&mut self, iterator: ObjectId, reference: bool) -> R<V> {
        let (keys, position) = self.iterators.get(&iterator).ok_or("iterator position")?;
        let Some((key, _)) = keys.get(*position) else { return Ok(V::Null) };
        let field = string(key)?;
        let object = self.object_iterator_backing(iterator)?;
        let object = self.initialize_lazy(object)?;
        let value = self.heap.property(object, field.as_bytes()).map_err(|_| "iterator field")?
            .filter(|value| !matches!(value, V::Undefined)).map(V::share);
        if !reference || value.is_none() {
            return Ok(value.unwrap_or(V::Null));
        }
        let class = self.object_class(&V::Object(object))?;
        if let Some(owner) = self.reflected_property_owner(&class, &field)
            .filter(|owner| owner.hook_contract.readonly.contains(&field))
        {
            return self.raise_error(format!("Cannot acquire reference to readonly property {}::${field}", owner.declared));
        }
        if let Some(value) = self.check_field_reference(&Frame::default(), &class, object, &field)? {
            return Ok(value);
        }
        let cell = self.heap.reference_property_at(object, &bytes(&field)?, None)
            .map_err(|_| "iterator property reference")?;
        self.note_property_reference(object, &field, cell);
        Ok(V::Reference(cell))
    }

    pub(super) fn object_iterator_method(
        &mut self, iterator: ObjectId, method: &str, args: &[V], frame: &Frame, line: Option<u32>,
    ) -> Option<R<V>> {
        match method.to_ascii_lowercase().as_str() {
            "rewind" => Some(self.object_iterator_rewind(iterator).map(|()| V::Null)),
            "current" => Some(self.object_iterator_current(iterator, false)),
            "getarraycopy" | "getflags" | "setflags" => {
                self.array_object_call(iterator, method, args, frame, line)
            }
            _ => None,
        }
    }
}
