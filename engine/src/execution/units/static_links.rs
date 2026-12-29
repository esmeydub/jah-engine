//! Static properties retain their original defaults independently of live bindings.
use super::{Request, R, V};

impl Request {
    pub(super) fn static_value(&self, c: &str, k: &str) -> R<V> {
        let value = self
            .classes
            .get(c)
            .and_then(|class| class.statics.get(k))
            .ok_or("missing static field")?;
        Ok(self
            .heap
            .dereference(value)
            .map_err(|_| "static reference")?
            .share())
    }
    pub(super) fn bind_static(&mut self, c: &str, k: &str) -> R<V> {
        let value = self
            .classes
            .get(c)
            .and_then(|class| class.statics.get(k))
            .ok_or("missing static field")?;
        let id = self
            .heap
            .reference_for(value)
            .map_err(|_| "static reference")?;
        self.write_static(c, k, V::Reference(id))?;
        Ok(V::Reference(id))
    }
    pub(super) fn write_static(&mut self, c: &str, k: &str, v: V) -> R<()> {
        let class = self.classes.get_mut(c).ok_or("static class")?;
        let slot = class.statics.get_mut(k).ok_or("missing static field")?;
        if let V::Reference(id) = slot {
            if !matches!(v, V::Reference(_)) {
                return self
                    .heap
                    .assign_reference(*id, &v)
                    .map_err(|_| "static write".into());
            }
        }
        if !class.static_defaults.contains_key(k) {
            class.static_defaults.insert(k.into(), slot.share());
        }
        *slot = v;
        Ok(())
    }
}
