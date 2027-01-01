//! Runtime reflection for native functions and their callable signatures.
use super::*;

#[derive(Clone)]
pub(super) struct NativeReflection {
    function: String,
    method: Option<(&'static str, &'static str)>,
}

#[derive(Clone, Copy)]
pub(super) struct NativeParameter {
    pub(super) name: &'static str,
    pub(super) optional: bool,
    ty: &'static str,
}

pub(super) fn parameter_specs(name: &str) -> &'static [NativeParameter] {
    match name {
        "sin" | "cos" | "is_finite" | "is_infinite" | "is_nan" => const { &[required("num", "float")] },
        "strlen" => const { &[required("string", "string")] },
        "exit" | "die" => const { &[optional("status", "string|int")] },
        "str_pad" => const { &[required("string", "string"), required("length", "int"), optional("pad_string", "string"), optional("pad_type", "int")] },
        "substr" => const { &[required("string", "string"), required("offset", "int"), optional("length", "?int")] },
        "iterator_to_array" => const { &[required("iterator", "Traversable|array"), optional("preserve_keys", "bool")] },
        "unserialize" => const { &[required("data", "string"), optional("options", "array")] },
        _ => &[],
    }
}

const fn required(name: &'static str, ty: &'static str) -> NativeParameter {
    NativeParameter { name, ty, optional: false }
}
const fn optional(name: &'static str, ty: &'static str) -> NativeParameter {
    NativeParameter { name, ty, optional: true }
}

impl Request {
    pub(super) fn reflect_native(
        &mut self, reflector: ObjectId, function: String, method: Option<(&'static str, &'static str)>,
    ) -> R<V> {
        let name = method.map_or(function.as_str(), |(_, method)| method);
        self.heap.set_property(reflector, &bytes("name")?, &text(name)?).map_err(|_| "native reflection name")?;
        if let Some((owner, _)) = method {
            self.heap.set_property(reflector, &bytes("class")?, &text(owner)?).map_err(|_| "native reflection owner")?;
        }
        self.reflected_native.insert(reflector, NativeReflection { function, method });
        Ok(V::Object(reflector))
    }

    pub(super) fn reflected_native_method(
        &mut self, frame: &Frame, info: NativeReflection, method: &str,
        mut args: Vec<V>, named: Vec<(String,V)>, line: Option<u32>,
    ) -> R<V> {
        let name = info.method.map_or(info.function.as_str(), |(_, name)| name);
        match method {
            "isInternal" => Ok(V::Bool(true)),
            "isUserDefined" => Ok(V::Bool(false)),
            "isAnonymous" => Ok(V::Bool(false)),
            "getName" | "getShortName" => text(name),
            "getNamespaceName" => text(""),
            "getFileName" | "getStartLine" | "getEndLine" | "inNamespace" | "getDocComment" => Ok(V::Bool(false)),
            "getAttributes" => self.attributes(&[], &frame.ctx, &args, super::reflection_attributes::FUNCTION),
            "getDeclaringClass" if info.method.is_some() => self.new_object("ReflectionClass", vec![text(info.method.unwrap().0)?]),
            "getClosure" if info.method.is_none() => self.closure_from_callable(frame, &[text(&info.function)?]),
            "getParameters" => {
                let signature = parameter_specs(&info.function);
                if signature.is_empty() {
                    return self.native_exception("ReflectionException", format!("Signature of {name} is unavailable"));
                }
                let mut parameters = self.array();
                for slot in signature {
                    let parameter = self.reflect("ReflectionParameter", &[("name", text(slot.name)?)])?;
                    self.native_parameters.insert(parameter, *slot);
                    parameters.append(V::Object(parameter)).map_err(|_| "native reflection parameters")?;
                }
                Ok(V::Array(parameters))
            }
            "invoke" | "invokeArgs" if info.method.is_none() => {
                let args = if method == "invokeArgs" {
                    let container = args.pop().ok_or("reflected native arguments")?;
                    if !args.is_empty() { return Err("reflected native argument count".into()); }
                    self.bind_evaluated_arguments(None, &container, true)?
                } else {
                    call_arguments::Arguments { values: args, named }
                };
                if args.named.is_empty() {
                    self.named_at(frame, &info.function, args.values, line, false)
                } else if super::native_arguments::has_signature(&info.function) {
                    self.invoke_named_native(frame, &info.function, args, line)
                } else {
                    self.raise_error(format!("Unknown named parameter ${}", args.named[0].0))
                }
            }
            _ => Err(format!("Native reflection operation {method} is unsupported")),
        }
    }

    pub(super) fn reflected_native_parameter(
        &mut self, frame: &Frame, parameter: NativeParameter, method: &str, line: Option<u32>,
    ) -> R<V> {
        match method {
            "getName" => text(parameter.name),
            "isCallable" | "isArray" => {
                self.unit_deprecation_at(frame, line, &format!(
                    "Method ReflectionParameter::{method}() is deprecated since 8.0, use ReflectionParameter::getType() instead"
                ))?;
                let expected = if method == "isCallable" { "callable" } else { "array" };
                Ok(V::Bool(parameter.ty.trim_start_matches('?') == expected))
            }
            "hasType" => Ok(V::Bool(true)),
            "isVariadic" | "isPassedByReference" => Ok(V::Bool(false)),
            "isOptional" => Ok(V::Bool(parameter.optional)),
            "allowsNull" => Ok(V::Bool(parameter.ty.starts_with('?'))),
            "getType" => {
                let source = format!("<?php {}", parameter.ty);
                let tokens = scan(source.as_bytes())?;
                let contract = super::call_types::Contract::read(&tokens,false).ok_or("native parameter type")?;
                let ty = super::reflection_types::ReflectedType::for_contract(&contract, &Context::default());
                self.allocate_reflected_type(ty)
            }
            "getClass" => {
                self.unit_deprecation_at(frame,line,"Method ReflectionParameter::getClass() is deprecated since 8.0, use ReflectionParameter::getType() instead")?;
                if let Some(class) = parameter.ty.split('|').find(|name| name.starts_with(char::is_uppercase)) {
                    self.new_object("ReflectionClass", vec![text(class)?])
                } else {
                    Ok(V::Null)
                }
            }
            _ => Err(format!("Native reflection parameter operation {method} is unsupported")),
        }
    }
}
