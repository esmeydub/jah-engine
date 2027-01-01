//! Magic methods use the proxy receiver while recursive access shares the
//! operation guard of the real backing object.
use super::*;

impl Request {
    pub(super) fn hook(
        &mut self, receiver: ObjectId, field: &str, method: &'static str, value: Option<V>,
    ) -> R<Option<V>> {
        self.invoke_magic_property(receiver, field, method, value, false)
    }

    pub(super) fn magic_reference(&mut self, receiver: ObjectId, field: &str) -> R<Option<V>> {
        self.invoke_magic_property(receiver, field, "__get", None, true)
    }

    fn invoke_magic_property(
        &mut self, receiver: ObjectId, field: &str, method: &'static str,
        value: Option<V>, reference: bool,
    ) -> R<Option<V>> {
        let class = self.objects.get(&receiver).ok_or("missing object")?.clone();
        let Some(function) = self.method(&class, method) else { return Ok(None) };
        if reference && !function.ctx.returns_ref {
            return Ok(None);
        }
        let guard = (receiver, field.to_owned(), method);
        if self.active_hooks.contains(&guard) {
            return Ok(None);
        }
        if !self.lazy_objects.is_empty() && !self.active_hooks.is_empty() {
            let storage = self.lazy_storage_without_initialization(receiver)?;
            for (active, key, operation) in &self.active_hooks {
                if *operation == method && key == field
                    && self.lazy_storage_without_initialization(*active)? == storage
                {
                    return Ok(None);
                }
            }
        }
        let mut arguments = vec![text(field)?];
        arguments.extend(value);
        self.active_hooks.insert(guard.clone());
        let result = self.call_result(function, &class, Some(receiver), arguments, reference);
        self.active_hooks.remove(&guard);
        result.map(Some)
    }
}
