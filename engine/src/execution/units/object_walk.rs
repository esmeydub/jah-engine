//! Walk object storage in insertion order, applying the property's reference
//! contract before a callback can write its value.
use super::*;

impl Request {
    pub(super) fn walk_object_properties(
        &mut self, object: ObjectId, callback: &V, extra: Option<&V>, by_reference: bool,
    ) -> R<V> {
        let object = self.initialize_lazy(object)?;
        let class = self.object_class(&V::Object(object))?;
        let fields = self.raw_object_array(object)?;
        self.work = self.work.checked_sub(fields.len()).ok_or("object walk work")?;
        for (key, _) in values(&V::Array(fields))? {
            let label = string(&key)?;
            let name = label.rsplit('\0').next().unwrap_or_default();
            let Some(value) = self.heap.property(object, name.as_bytes()).map_err(|_| "object walk property")?
                .filter(|value| !matches!(value, V::Undefined)).map(V::share)
            else { continue };
            let value = if by_reference {
                if let Some(owner) = self.reflected_property_owner(&class, name)
                    .filter(|owner| owner.hook_contract.readonly.contains(name))
                {
                    return self.raise_error(format!("Cannot acquire reference to readonly property {}::${name}", owner.declared));
                }
                let cell = self.heap.reference_property_at(object, &bytes(name)?, None)
                    .map_err(|_| "object walk reference")?;
                self.note_property_reference(object, name, cell);
                V::Reference(cell)
            } else {
                self.dynamic_return(value)?
            };
            let mut arguments = vec![value, key];
            arguments.extend(extra.iter().map(|value| value.share()));
            self.invoke(callback, arguments)?;
        }
        Ok(V::Bool(true))
    }
}
