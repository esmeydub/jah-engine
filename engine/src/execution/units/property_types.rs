//! Built-in scalar and resolved class contracts for unit property writes.
use super::*;

impl Request {
    pub(super) fn declared_field_contract(&self, id: ObjectId, field: &str) -> Option<(&call_types::Contract, &Context)> {
        let class = self.objects.get(&id)?;
        let owner = self.reflected_property_owner(class, field)?;
        owner.field_contracts.get(field).map(|(contract, scope)| (contract, scope))
    }

    pub(super) fn convert_field(&mut self, id: ObjectId, field: &str, value: V) -> R<Option<V>> {
        if matches!(value, V::Undefined | V::Reference(_)) {
            return Ok(Some(value));
        }
        let Some((contract, scope)) = self.declared_field_contract(id, field) else {
            return Ok(Some(value));
        };
        let (contract, scope) = (contract.clone(), scope.clone());
        self.coerce_call_value(&scope, &contract, &value, self.call_trace.site_strict())
    }

    pub(super) fn field_contract_label(&self, object: ObjectId, field: &str) -> R<(String, String)> {
        let class = self.object_class(&V::Object(object))?;
        let owner = self.reflected_property_owner(&class, field).ok_or("property owner")?;
        let (contract, scope) = self.declared_field_contract(object, field).ok_or("property contract")?;
        let owner = anonymous_classes::display(&owner.declared).unwrap_or(&owner.declared);
        let name = format!("{owner}::${field}");
        let contract = super::reflection_types::ReflectedType::for_contract(contract, scope).render();
        Ok((name, contract))
    }

    pub(super) fn checked_field_value(&mut self, id: ObjectId, field: &str, value: V) -> R<V> {
        if let Some(converted) = self.convert_field(id, field, value.share())? {
            return Ok(converted);
        }
        let (name, contract) = self.field_contract_label(id, field)?;
        let kind = self.value_type(&value)?;
        self.native_exception("TypeError", format!("Cannot assign {kind} to property {name} of type {contract}"))
    }

    pub(super) fn convert_field_scalar(&mut self, allowed: &[&str], value: &V) -> R<Option<V>> {
        let numeric_string = if let V::Bytes(value) = value {
            std::str::from_utf8(value.as_bytes()).ok().map(str::trim)
        } else {
            None
        };
        if allowed.contains(&"int") {
            let candidate = match value {
                V::Bool(flag) => Some(i64::from(*flag)),
                V::Float(number)
                    if number.is_finite()
                        && *number >= i64::MIN as f64
                        && *number < -(i64::MIN as f64) =>
                {
                    Some(*number as i64)
                }
                V::Bytes(_) => numeric_string.and_then(|raw| raw.parse::<i64>().ok()),
                _ => None,
            };
            if let Some(number) = candidate {
                return Ok(Some(V::Int(number)));
            }
        }
        if allowed.contains(&"float") {
            let candidate = match value {
                V::Int(number) => Some(*number as f64),
                V::Bool(flag) => Some(i64::from(*flag) as f64),
                V::Bytes(_) => numeric_string
                    .and_then(|raw| raw.parse::<f64>().ok())
                    .filter(|value| value.is_finite()),
                _ => None,
            };
            if let Some(number) = candidate {
                return Ok(Some(V::Float(number)));
            }
        }
        if allowed.contains(&"string") {
            if matches!(value, V::Int(_) | V::Bool(_) | V::Float(_)) {
                return Ok(Some(text(&string(value)?)?));
            }
            if let V::Object(object) = value {
                if self.streams.contains_key(object) {
                    return Ok(None);
                }
                let class = self.object_class(&V::Object(*object))?;
                if self.method(&class, "__toString").is_some() {
                    let output = self.dispatch(&Frame::default(), value, "__toString", vec![])?;
                    if matches!(output, V::Bytes(_)) {
                        return Ok(Some(output));
                    }
                }
            }
        }
        if allowed.contains(&"bool") && matches!(value, V::Int(_) | V::Float(_) | V::Bytes(_)) {
            return Ok(Some(V::Bool(yes(value)?)));
        }
        Ok(None)
    }
}
