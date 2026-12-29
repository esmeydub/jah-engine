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

impl Class {
    pub(super) fn register_enum_case(&mut self, name: &str, backing: V) {
        self.enum_values.insert(name.into(), backing);
        self.cases.push(name.into());
        self.constant_order.push(name.into());
        if !self.constants.contains_key(name) {
            self.constants.insert(name.into(), V::Undefined);
        }
    }
}

impl Request {
    pub(super) fn allocate_enum_case(&mut self, owner: &str, key: &str, backing: &V) -> R<V> {
        let name = text(key)?;
        let object = if matches!(backing, V::Null) {
            self.reflect(owner, &[("name", name)])?
        } else {
            self.reflect(owner, &[("name", name), ("value", backing.share())])?
        };
        Ok(V::Object(object))
    }

    pub(super) fn realize_enum_case(&mut self, class: &str, key: &str) -> R<V> {
        let class = class.to_ascii_lowercase();
        let decl = self.classes.get(&class).ok_or("enum class")?;
        let backing = decl.enum_values.get(key).ok_or("enum case")?.share();
        if let Some(value @ V::Object(_)) = decl.constants.get(key) {
            return Ok(value.share());
        }
        let owner = decl.declared.clone();
        let value = self.allocate_enum_case(&owner, key, &backing)?;
        self.classes.get_mut(&class).ok_or("enum class")?.constants.insert(key.into(), value.share());
        Ok(value)
    }

    pub(super) fn validate_backed_enum(&mut self, class: &str) -> R<()> {
        let key = class.to_ascii_lowercase();
        let decl = self.classes.get(&key).ok_or("enum class")?;
        if decl.enum_backing.is_none() || decl.enum_validated {
            return Ok(());
        }
        self.work = self.work.checked_sub(decl.cases.len()).ok_or("enum backing work limit")?;
        let mut seen = Map::new();
        for name in &decl.cases {
            let key = match &decl.enum_values[name] {
                V::Int(value) => Key::int(*value),
                V::Bytes(value) => Key::bytes(value.as_bytes()),
                _ => return Err("invalid enum backing value".into()),
            };
            if let Some(previous) = seen.insert(key, name) {
                let message = format!("Duplicate value in enum {} for cases {previous} and {name}", decl.declared);
                return self.raise_error(message);
            }
        }
        let cases = decl.cases.clone();
        for name in cases {
            self.realize_enum_case(&key, &name)?;
        }
        self.classes.get_mut(&key).ok_or("enum class")?.enum_validated = true;
        Ok(())
    }

    pub(super) fn enum_constants(&mut self, class: &str) -> R<V> {
        let id = class.to_ascii_lowercase();
        let names = self.classes.get(&id).ok_or("reflected enum")?.constant_order.clone();
        let mut output = self.array();
        for name in names {
            let is_case = self.classes[&id].enum_values.contains_key(&name);
            let value = if is_case { self.realize_enum_case(class, &name)? } else { self.class_constant_value(class, &name)? };
            output.set(Key::bytes(name.as_bytes()), value).map_err(|_| "constant list")?;
        }
        Ok(V::Array(output))
    }

    pub(super) fn call_enum_native(&mut self, frame: &Frame, class: &str, method: &str, args: &[V]) -> R<V> {
        let id = class.to_ascii_lowercase();
        let decl = self.classes.get(&id).ok_or("enum class")?;
        if method == "cases" {
            let names = decl.cases.clone();
            let values = names.iter().map(|name| self.realize_enum_case(&id, name)).collect::<R<Vec<_>>>()?;
            return self.list(&values);
        }
        let backed = decl.enum_backing.as_ref().ok_or("enum backing type")?.clone();
        let owner = decl.declared.clone();
        let [value] = args else {
            return self.native_exception("ArgumentCountError",
                format!("{owner}::{method}() expects exactly 1 argument, {} given", args.len()));
        };
        let value = self.dynamic_return(value.share())?;
        let contract = call_types::Contract { groups: vec![vec![backed.clone()]] };
        let converted = self.coerce_call_value(&frame.ctx, &contract, &value, self.call_trace.site_strict())?;
        let Some(value) = converted else {
            let actual = self.call_diagnostic_type(&value)?;
            return self.native_exception("TypeError",
                format!("{owner}::{method}(): Argument #1 ($value) must be of type {backed}, {actual} given"));
        };
        self.validate_backed_enum(&id)?;
        let decl = self.classes.get(&id).ok_or("enum class")?;
        for name in &decl.cases {
            if yes(&expr::binary("===", &value, &decl.enum_values[name])?)? {
                return Ok(decl.constants[name].share());
            }
        }
        if method == "tryFrom" {
            return Ok(V::Null);
        }
        let label = if backed == "string" { format!("\"{}\"", string(&value)?) } else { string(&value)? };
        self.native_exception("ValueError", format!("{label} is not a valid backing value for enum {owner}"))
    }
}
