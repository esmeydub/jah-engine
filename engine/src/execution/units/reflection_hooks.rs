//! Reflection methods expose the actual accessor and its declared attributes.
use super::*;

impl Request {
    pub(super) fn ensure_property_hook_enum(&mut self) -> R<()> {
        const KIND: &str = "propertyhooktype";
        if self.classes.contains_key(KIND) {
            return Ok(());
        }
        let mut class = Class {
            kind: "enum".into(),
            declared: "PropertyHookType".into(),
            ..Default::default()
        };
        super::enums::declare_metadata(&mut class, Some("string"))?;
        for (name, value) in [("Get", "get"), ("Set", "set")] {
            let object = self.reflect(&class.declared, &[("name", text(name)?), ("value", text(value)?)])?;
            class.cases.push(name.into());
            class.constant_order.push(name.into());
            class.constants.insert(name.into(), V::Object(object));
        }
        self.classes.insert(KIND.into(), class);
        Ok(())
    }

    pub(super) fn reflect_property_hooks(
        &mut self, reflector: ObjectId, property: &str, method: &str, args: &[V],
    ) -> R<V> {
        let owner = string(self.heap.property(reflector,b"class").map_err(|_| "property metadata")?.ok_or("property class")?)?;
        if method == "getHooks" {
            let mut output = self.array();
            for (setter, name) in [(false, "get"), (true, "set")] {
                if let Some(hook) = self.reflected_property_hook(&owner, property, setter) {
                    let value = self.reflect_hook(hook)?;
                    output.set(Key::bytes(name.as_bytes()), value).map_err(|_| "hook list")?;
                }
            }
            return Ok(V::Array(output));
        }
        let value = args.first().ok_or("reflection hook type")?;
        let V::Object(id) = value else {
            let kind = self.value_type(value)?;
            return self.native_exception("TypeError", format!(
                "ReflectionProperty::{method}(): Argument #1 ($type) must be of type PropertyHookType, {kind} given",
            ));
        };
        let class = self.object_class(value)?;
        if class != "PropertyHookType" {
            return self.native_exception("TypeError", format!(
                "ReflectionProperty::{method}(): Argument #1 ($type) must be of type PropertyHookType, {class} given",
            ));
        }
        let setter = matches!(self.heap.property(*id,b"value").map_err(|_| "hook case")?,
            Some(V::Bytes(bytes)) if bytes.as_bytes() == b"set");
        let hook = self.reflected_property_hook(&owner, property, setter);
        if method == "hasHook" {
            return Ok(V::Bool(hook.is_some()));
        }
        match hook {
            Some(hook) => self.reflect_hook(hook),
            None => Ok(V::Null),
        }
    }

    fn reflected_property_hook(&self, owner: &str, property: &str, setter: bool) -> Option<Rc<Accessor>> {
        let mut class = owner;
        while let Some(declaration) = self.lookup_declared_type(class) {
            if let Some(hook) = declaration.hooks.get(&(property.to_owned(), setter)) {
                return Some(hook.clone());
            }
            class = &declaration.base;
        }
        None
    }

    fn reflect_hook(&mut self, hook: Rc<Accessor>) -> R<V> {
        let attributes = [("name", text(&hook.ctx.function)?), ("class", text(&hook.ctx.class)?)];
        let id = self.reflect("ReflectionMethod", &attributes)?;
        self.reflected_hooks.insert(id, hook);
        Ok(V::Object(id))
    }

    pub(super) fn reflected_hook_method(&mut self, hook: Rc<Accessor>, method: &str, mut args: Vec<V>) -> R<V> {
        match method {
            "getName" => text(&hook.ctx.function),
            "getDeclaringClass" => self.new_object("ReflectionClass", vec![text(&hook.ctx.class)?]),
            "isStatic" => Ok(V::Bool(false)),
            "returnsReference" => Ok(V::Bool(hook.ctx.returns_ref)),
            "getAttributes" => self.attributes(&hook.attributes, &hook.ctx, &args, super::reflection_attributes::METHOD),
            "invoke" | "invokeArgs" => {
                let Some(V::Object(receiver)) = args.first() else {
                    return self.native_exception("ReflectionException", "Trying to invoke non static method without an object".into());
                };
                let receiver = *receiver;
                let class = self.object_class(&V::Object(receiver))?;
                if !self.is_a(&class, &hook.ctx.class) {
                    return self.native_exception("ReflectionException", "Given object is not an instance of the class this method was declared in".into());
                }
                args.remove(0);
                if method == "invokeArgs" {
                    let args = args.first().ok_or("reflected hook arguments")?;
                    let positional = values(args)?.into_iter().map(|(_, value)| value).collect();
                    self.run_accessor_arguments(receiver, &hook, positional, false)
                } else {
                    self.run_accessor_arguments(receiver, &hook, args, false)
                }
            }
            _ => Err(format!("Reflected property hook method {method} unsupported")),
        }
    }
}
