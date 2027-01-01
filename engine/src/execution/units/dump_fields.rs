//! Restore declared typed slots in dumps after a property has been unset.
use super::*;

pub(super) fn with_missing_types<'a>(
    names: &'a Names<'_>, id: ObjectId, fields: &'a [(ByteString, V)],
) -> Option<Vec<(&'a [u8], &'a V)>> {
    let mut class = names.0.get(&id)?.as_str();
    let mut chain = Vec::new();
    while let Some(declaration) = names.1.get(&class.to_ascii_lowercase()) {
        chain.push(declaration);
        class = &declaration.base;
    }
    if !chain.iter().any(|declaration| declaration.field_types.keys().any(|key| {
        !fields.iter().any(|(field, _)| field.as_bytes() == key.as_bytes())
    })) {
        return None;
    }

    let mut result = Vec::new();
    for declaration in chain.into_iter().rev() {
        for key in &declaration.field_order {
            let bytes = key.as_bytes();
            let field = fields.iter().find(|(field, _)| field.as_bytes() == bytes)
                .map(|(_, value)| value)
                .or_else(|| declaration.field_types.contains_key(key).then_some(&V::Undefined));
            if let Some(field) = field {
                if !result.iter().any(|&(name, _)| name == bytes) {
                    result.push((bytes, field));
                }
            }
        }
    }
    for (key, value) in fields {
        if !result.iter().any(|&(name, _)| name == key.as_bytes()) {
            result.push((key.as_bytes(), value));
        }
    }
    Some(result)
}
