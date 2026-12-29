//! Reflection of declarations and explicit calls to the immediate parent hook.
use super::*;

const STATIC: i64 = 16;
const PUBLIC: i64 = 1;
const PROTECTED: i64 = 2;
const PRIVATE: i64 = 4;
const READONLY: i64 = 128;

impl Request {
    pub(super) fn reflected_property_owner<'a>(
        &'a self,
        subject: &str,
        name: &str,
    ) -> Option<&'a Class> {
        let mut class = subject;
        while let Some(decl) = self.classes.get(&class.to_ascii_lowercase()) {
            if decl.property_order.iter().any(|property| property == name) {
                return Some(decl);
            }
            class = &decl.base;
        }
        None
    }

    pub(super) fn reflected_property_list(&mut self, subject: &str, args: &[V]) -> R<V> {
        let mask = match args.first() {
            None | Some(V::Null) => 0,
            Some(V::Int(mask)) => *mask,
            _ => return Err("property filter".into()),
        };
        let mut cur = subject;
        let mut seen = HashSet::new();
        let mut entries = Vec::new();
        while let Some(decl) = self.classes.get(&cur.to_ascii_lowercase()) {
            for name in &decl.property_order {
                let access = visibility(decl, name);
                if (!cur.eq_ignore_ascii_case(subject) && access == PRIVATE)
                    || !seen.insert(name.clone())
                {
                    continue;
                }
                let modifier = access
                    | if decl.statics.contains_key(name) {
                        STATIC
                    } else {
                        0
                    };
                if mask == 0 || mask & modifier != 0 {
                    entries.push((decl.declared.clone(), name.clone()));
                }
            }
            cur = &decl.base;
        }
        let mut out = self.array();
        for (class, name) in entries {
            let property =
                self.new_object("ReflectionProperty", vec![text(&class)?, text(&name)?])?;
            out.append(property).map_err(|_| "property list")?;
        }
        Ok(V::Array(out))
    }

    pub(super) fn property_metadata(&self, id: ObjectId, key: &str, method: &str) -> Option<R<V>> {
        let owner = string(self.heap.property(id, b"class").ok()??).ok()?;
        let decl = self.classes.get(&owner.to_ascii_lowercase())?;
        let static_ = decl.statics.contains_key(key);
        let access = visibility(decl, key);
        let result = match method {
            "isStatic" => V::Bool(static_),
            "isPrivate" => V::Bool(access == PRIVATE),
            "isProtected" => V::Bool(access == PROTECTED),
            "isPublic" => V::Bool(access == PUBLIC),
            "isReadOnly" => V::Bool(decl.hook_contract.readonly.contains(key)),
            "isPrivateSet" => V::Bool(decl.set_visibility.get(key).is_some_and(|setter| setter.modifier() == 4096)),
            "isProtectedSet" => V::Bool(decl.set_visibility.get(key).is_some_and(|setter| setter.modifier() == 2048)),
            "getModifiers" => V::Int(access | if static_ { STATIC } else { 0 }
                | if decl.hook_contract.readonly.contains(key) { READONLY } else { 0 }
                | decl.set_visibility.get(key).map_or(0, |setter| setter.modifier())) ,
            "isVirtual" => V::Bool(!static_ && !decl.fields.contains_key(key)),
            "hasDefaultValue" => V::Bool(
                static_
                    || decl.fields.contains_key(key)
                        && (!decl.field_types.contains_key(key)
                            || !decl.no_field_default.contains(key)),
            ),
            "getDefaultValue" => (if static_ {
                decl.static_defaults.get(key)
            } else {
                decl.fields.get(key)
            })
            .map_or(V::Null, V::share),
            _ => return None,
        };
        Some(Ok(result))
    }


}

fn visibility(class: &Class, name: &str) -> i64 {
    match class.visibility.get(name).map(String::as_str) {
        Some("private") => PRIVATE,
        Some("protected") => PROTECTED,
        _ => PUBLIC,
    }
}
