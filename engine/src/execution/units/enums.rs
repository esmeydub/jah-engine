//! Declaration metadata and reflection for the built-in members of PHP enums.
use super::*;

pub(super) fn declare_metadata(class: &mut Class, backing: Option<&str>) -> R<()> {
    class.interfaces.push("UnitEnum".into());
    add_property(class, "name", "string");
    if let Some(ty) = backing {
        if !matches!(ty, "int" | "string") {
            return Err("invalid enum backing type".into());
        }
        class.enum_backing = Some(ty.into());
        class.interfaces.push("BackedEnum".into());
        add_property(class, "value", ty);
    }
    Ok(())
}

fn add_property(class: &mut Class, name: &str, ty: &str) {
    class.property_order.push(name.into());
    class.field_order.push(name.into());
    class.fields.insert(name.into(), V::Undefined);
    class.no_field_default.insert(name.into());
    class.field_types.insert(name.into(), ty.into());
    class.hook_contract.readonly.insert(name.into());
    class
        .set_visibility
        .insert(name.into(), property_access::Setter::Protected);
}

impl Request {
    pub(super) fn enum_object(&self, id: ObjectId) -> bool {
        self.objects
            .get(&id)
            .and_then(|class| self.classes.get(&class.to_ascii_lowercase()))
            .is_some_and(|class| class.kind == "enum")
    }

    pub(super) fn enum_method_name(&self, class: &str, method: &str) -> Option<&'static str> {
        let decl = self.classes.get(&class.to_ascii_lowercase())?;
        if decl.kind != "enum" {
            return None;
        }
        if method.eq_ignore_ascii_case("cases") {
            return Some("cases");
        }
        if decl.enum_backing.is_some() {
            if method.eq_ignore_ascii_case("from") {
                return Some("from");
            }
            if method.eq_ignore_ascii_case("tryFrom") {
                return Some("tryFrom");
            }
        }
        None
    }

    pub(super) fn reflect_enum_method(
        &mut self,
        object: ObjectId,
        class: &str,
        method: &str,
    ) -> R<V> {
        let name = text(method)?;
        let class = text(
            &self
                .classes
                .get(&class.to_ascii_lowercase())
                .ok_or("enum class")?
                .declared,
        )?;
        self.heap
            .set_property(object, &bytes("name")?, &name)
            .map_err(|_| "reflection enum method name")?;
        self.heap
            .set_property(object, &bytes("class")?, &class)
            .map_err(|_| "reflection enum method class")?;
        Ok(V::Object(object))
    }

    pub(super) fn reflected_enum_method(&mut self, object: ObjectId, method: &str) -> Option<R<V>> {
        let name = self.heap.property(object, b"name").ok()??.share();
        let class = self.heap.property(object, b"class").ok()??.share();
        self.enum_method_name(&string(&class).ok()?, &string(&name).ok()?)?;
        Some(match method {
            "getName" => Ok(name),
            "isInternal" | "isStatic" | "isPublic" => Ok(V::Bool(true)),
            "isUserDefined" | "isPrivate" | "isProtected" => Ok(V::Bool(false)),
            "getDeclaringClass" => self.new_object("ReflectionClass", vec![class]),
            _ => return None,
        })
    }
}
