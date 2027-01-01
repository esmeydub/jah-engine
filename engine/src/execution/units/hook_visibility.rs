//! Visibility follows the hook declaration even when there is no stored field.
use super::*;

impl Request {
    pub(super) fn lexical_private_hook_owner(&self, frame: &Frame, object: ObjectId, field: &str) -> Option<&Class> {
        let actual = self.objects.get(&object)?;
        let declaration = self.reflected_property_owner(actual, field)?;
        let lexical = self.lookup_declared_type(&frame.ctx.class)?;
        if lexical.declared.eq_ignore_ascii_case(&declaration.declared)
            || (declaration.fields.contains_key(field) && lexical.fields.contains_key(field))
            || ![declaration, lexical].into_iter()
                .any(|owner| owner.hooks.keys().any(|(name, _)| name == field))
            || !self.is_a(actual, &lexical.declared)
        {
            return None;
        }
        let private = lexical.visibility.get(field).is_some_and(|visibility| visibility == "private");
        let instance = !lexical.statics.contains_key(field);
        (private && instance).then_some(lexical)
    }

    pub(super) fn hooked_field_visibility(&self, frame: &Frame, object: ObjectId, field: &str) -> Option<(&str, &str)> {
        if let Some(owner) = self.lexical_private_hook_owner(frame, object, field) {
            return Some((&owner.declared, "private"));
        }
        let class = self.objects.get(&object)?;
        let declaration = self.reflected_property_owner(class, field)?;
        if declaration.hooks.keys().any(|(name, _)| name == field) {
            let visibility = declaration.visibility.get(field).map_or("public", String::as_str);
            Some((&declaration.declared, visibility))
        } else {
            None
        }
    }
}
