//! Resolve inherited accessors independently of backing storage.
use super::*;

impl Request {
    pub(in crate::execution::units) fn accessor(&mut self, f: &Frame, o: ObjectId, k: &str, write: bool) -> R<Option<Rc<Accessor>>> {
        if f.ctx.property == k && matches!(f.vars.get("$this"),Some(V::Object(id)) if *id==o) {
            return Ok(None);
        }
        let class = self.objects.get(&o).ok_or("accessor class")?;
        let mut name = class.as_str();
        if let Some(lexical) = self.lexical_private_hook_owner(f, o, k) {
            let hook = lexical.hooks.get(&(k.to_owned(), write)).cloned();
            if hook.is_some() || lexical.fields.contains_key(k) {
                return Ok(hook);
            }
            let mode = if write { "read-only" } else { "write-only" };
            let owner = &lexical.declared;
            return self.raise_error(format!("Property {owner}::${k} is {mode}"));
        }
        let getter_or_setter = (k.to_owned(), write);
        let opposite = (k.to_owned(), !write);
        let mut virtual_owner = None;
        let mut has_storage = false;
        let mut has_declaration = false;
        while let Some(declaration) = self.lookup_declared_type(name) {
            name = &declaration.base;
            if has_declaration
                && declaration.visibility.get(k).is_some_and(|access| access == "private")
            {
                // A private ancestor property is a separate declaration.
                continue;
            }
            if let Some(hook) = declaration.hooks.get(&getter_or_setter) {
                return Ok(Some(hook.clone()));
            }
            if declaration.fields.contains_key(k) {
                has_storage = true;
                has_declaration = true;
            } else if declaration.hooks.contains_key(&opposite) {
                virtual_owner.get_or_insert(&declaration.declared);
                has_declaration = true;
            }
        }
        if let Some(owner) = virtual_owner.filter(|_| !has_storage) {
            let mode = if write { "read-only" } else { "write-only" };
            return self.raise_error(format!("Property {owner}::${k} is {mode}"));
        }
        Ok(None)
    }
}
