//! Constructor promotion records real properties and initializes through hooks.
use super::*;

impl Request {
    pub(super) fn declare_promoted_properties(
        &mut self, class: &mut Class, scope: &Context, params: &Tokens,
    ) -> R<()> {
        for param in parts(params) {
            let hook_block = param.last().filter(|token| token.s() == "{");
            let visibility = property_access::read_visibility(param)
                .or_else(|| (property_access::explicit_setter(param).is_some() || hook_block.is_some()).then_some("public"));
            let Some(visibility) = visibility else { continue };
            let position = param.iter().position(|token| token.s().starts_with('$')).ok_or("promotion")?;
            let name = param[position].s().trim_start_matches('$');
            if class.property_order.iter().any(|property| property == name) {
                return Err("duplicate promoted property".into());
            }
            class.property_order.push(name.into());
            class.visibility.insert(name.into(), visibility.into());
            super::declarations::record_field_type(class, scope, &param[..=position], name, false);
            if let Some(setter) = property_access::explicit_setter(param) {
                class.set_visibility.insert(name.into(), setter);
            }
            if class.readonly_class || seek(param, "readonly").is_ok() {
                class.hook_contract.readonly.insert(name.into());
            }
            let backed = match hook_block {
                Some(hooks) => self.declare_hooks(class, scope, name, hooks.body(), false)?,
                None => true,
            };
            if backed {
                let initial = if hook_block.is_some() && class.field_types.contains_key(name) {
                    V::Undefined
                } else {
                    V::Null
                };
                class.fields.insert(name.into(), initial);
                class.field_order.push(name.into());
            }
        }
        Ok(())
    }

    pub(super) fn initialize_promoted_property(
        &mut self, frame: &Frame, object: ObjectId, name: &str, value: &V,
    ) -> R<()> {
        let class = self.object_class(&V::Object(object))?;
        if self.hooked_property_owner(&class, name).is_some() {
            let value = self.dynamic_return(value.share())?;
            return self.write_field(frame, object, name, value);
        }
        if let V::Reference(cell) = value {
            return self.bind_tracked_property(object, name, *cell);
        }
        self.heap.set_property(object, &bytes(name)?, value).map_err(|_| "parameter promotion".into())
    }
}
