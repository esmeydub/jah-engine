//! Static property cells distinguish their declaration defaults from live
//! values and keep type obligations when a property is bound by reference.
use super::*;

#[derive(Clone)]
pub(super) struct StaticContract {
    ty: call_types::Contract,
    scope: Context,
}

impl StaticContract {
    pub(super) fn rebind(&self, class: &str) -> Self {
        let mut scope = self.scope.clone();
        scope.class = class.into();
        scope.called = class.into();
        Self { ty: self.ty.clone(), scope }
    }

    pub(super) fn normalized_type(&self, class: &str, parent: &str) -> Vec<Vec<String>> {
        self.ty.normalized_type(&self.scope, class, parent)
    }

    pub(super) fn permits_float(&self) -> bool {
        self.ty.permits("float") || self.ty.permits("mixed")
    }

    pub(super) fn label(&self) -> String {
        super::reflection_types::ReflectedType::for_contract(&self.ty, &self.scope).render()
    }
}

impl Request {
    pub(super) fn record_static_contract(
        &mut self, class: &mut Class, scope: &Context, tokens: &Tokens, field: &str, has_default: bool, value: V,
    ) -> R<V> {
        let signature: Vec<_> = tokens.iter().take_while(|token| !token.s().starts_with('$'))
            .filter(|token| !matches!(token.s(), "static" | "var" | "final")).cloned().collect();
        let Some(ty) = call_types::Contract::read(&signature, false) else { return Ok(value) };
        let contract = StaticContract { ty, scope: scope.clone() };
        let value = if has_default {
            let Some(converted) = self.coerce_call_value(scope, &contract.ty, &value, true)? else {
                let actual = self.value_type(&value)?;
                let expected = contract.label();
                let line = tokens.first().and_then(|token| self.call_trace.line_at(scope, token.pos)).unwrap_or(1);
                return self.composition_error(scope, line, format!(
                    "Cannot use {actual} as default value for property {}::${field} of type {expected}", scope.class,
                )).map(|()| V::Undefined);
            };
            converted
        } else {
            V::Undefined
        };
        class.static_contracts.insert(field.into(), contract);
        Ok(value)
    }

    pub(super) fn static_contract(&self, class: &str, field: &str) -> Option<&StaticContract> {
        self.classes.get(class)?.static_contracts.get(field)
    }

    pub(super) fn convert_static(&mut self, class: &str, field: &str, value: &V, strict: bool) -> R<Option<V>> {
        let Some(contract) = self.static_contract(class, field).cloned() else {
            return Ok(Some(value.share()));
        };
        self.coerce_call_value(&contract.scope, &contract.ty, value, strict)
    }

    pub(super) fn static_value(&self, class: &str, field: &str) -> R<V> {
        let value = self.classes.get(class).and_then(|class| class.statics.get(field))
            .ok_or("missing static field")?;
        Ok(self.heap.dereference(value).map_err(|_| "static reference")?.share())
    }

    pub(super) fn read_static(&mut self, class: &str, field: &str, required: bool) -> R<V> {
        let value = self.static_value(class, field)?;
        if matches!(value, V::Undefined) {
            if required {
                let owner = &self.classes.get(class).ok_or("static class")?.declared;
                return self.raise_error(format!("Typed static property {owner}::${field} must not be accessed before initialization"));
            }
            return Ok(V::Null);
        }
        Ok(value)
    }

    pub(super) fn bind_static(&mut self, frame: &Frame, class: &str, field: &str) -> R<V> {
        let slot = self.classes.get(class).and_then(|class| class.statics.get(field))
            .ok_or("missing static field")?;
        if let V::Reference(cell) = slot {
            return Ok(V::Reference(*cell));
        }
        let value = if matches!(slot, V::Undefined) {
            if self.convert_static(class, field, &V::Null, true)?.is_none() {
                let owner = &self.classes.get(class).ok_or("static class")?.declared;
                return self.raise_error(format!("Cannot access uninitialized non-nullable property {owner}::${field} by reference"));
            }
            V::Null
        } else {
            slot.share()
        };
        let cell = self.heap.reference_for(&value).map_err(|_| "static reference")?;
        self.write_static(frame, class, field, V::Reference(cell))?;
        Ok(V::Reference(cell))
    }

    pub(super) fn write_static(&mut self, frame: &Frame, class: &str, field: &str, value: V) -> R<V> {
        let slot = self.classes.get(class).and_then(|class| class.statics.get(field))
            .ok_or("missing static field")?;
        if matches!(value, V::Undefined) {
            let owner = &self.classes.get(class).ok_or("static class")?.declared;
            return self.raise_error(format!("Attempt to unset static property {owner}::${field}"));
        }
        let finalizer = self.replaced_value_finalizer(Some(slot))?;
        let previous = match slot { V::Reference(cell) => Some(*cell), _ => None };
        let cell = match value { V::Reference(cell) => Some(cell), _ => None };
        let original = self.heap.dereference(&value).map_err(|_| "static property value")?.share();
        let owner = super::property_references::Owner::Static { class: class.into(), field: field.into() };
        let strict = self.call_trace.scope_strict(&frame.ctx);
        let Some(converted) = self.convert_static(class, field, &original, strict)? else {
            return self.incompatible_property_value(&owner, &original, false);
        };
        if let (None, Some(previous)) = (cell, previous) {
            self.assign_tracked_reference(previous, &original)?;
            let assigned = self.static_value(class, field)?;
            self.finish_replacement(frame, finalizer, std::slice::from_ref(&assigned))?;
            return Ok(assigned);
        }
        let result = converted.share();
        let value = if let Some(cell) = cell {
            if self.check_typed_binding(cell, &owner, &original, &converted)? {
                self.heap.assign_reference(cell, &converted).map_err(|_| "static alias coercion")?;
            }
            self.note_static_reference(class, field, cell);
            V::Reference(cell)
        } else {
            converted
        };
        let declaration = self.classes.get_mut(class).ok_or("static class")?;
        let slot = declaration.statics.get_mut(field).ok_or("missing static field")?;
        if !declaration.static_defaults.contains_key(field) {
            declaration.static_defaults.insert(field.into(), slot.share());
        }
        *slot = value.share();
        self.finish_replacement(frame, finalizer, std::slice::from_ref(&value))?;
        if cell.is_some() {
            return self.dynamic_return(value);
        }
        Ok(result)
    }
}
