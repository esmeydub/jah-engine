//! Build PHP's textual reflection from the active declaration metadata.
use super::*;
use std::fmt::{self, Write};

struct Export(String);

impl Write for Export {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        if text.len() > OUTPUT_LIMIT.saturating_sub(self.0.len()) {
            return Err(fmt::Error);
        }
        self.0.push_str(text);
        Ok(())
    }
}

impl Export {
    fn write(&mut self, args: fmt::Arguments<'_>) -> R<()> {
        self.write_fmt(args).map_err(|_| "reflection export limit".into())
    }
}

impl Request {
    pub(super) fn export_reflected_callable(&mut self, function: &Function, class: &str) -> R<V> {
        let mut output = Export(String::new());
        if class == "ReflectionMethod" {
            self.write_reflected_method(&mut output, "", &function.ctx.class, None, function)?;
        } else {
            let kind = if function.ctx.function_closure || function.ctx.method_closure
                || function.ctx.function.ends_with("{closure}") { "Closure" } else { "Function" };
            let name = super::closure_debug::reflection_function_name(&function.ctx);
            output.write(format_args!("{kind} [ <user> function {name} ] {{\n"))?;
            self.write_reflected_source(&mut output, "  ", &function.ctx)?;
            self.write_reflected_signature(&mut output, "  ", function)?;
            output.write(format_args!("}}\n"))?;
        }
        self.finish_reflection_export(output)
    }

    pub(super) fn export_reflected_class(&mut self, name: &str) -> R<V> {
        let mut output = Export(String::new());
        let class = self.lookup_declared_type(name).ok_or("native class export unavailable")?;
        let parent = if class.base.is_empty() { String::new() } else { format!(" extends {}", class.base) };
        let declared = class.declared.clone();
        let modifier = if class.is_abstract { "abstract " } else { "" };
        let label = match class.kind.as_str() { "trait" => "Trait", "interface" => "Interface", _ => "Class" };
        let type_name = if class.kind == "enum" { "class".to_owned() } else { class.kind.clone() };
        let origin = class.origin.clone();
        let interface_values = self.reflected_interfaces(name, false)?;
        let interface_names = values(&interface_values)?.iter().map(|(_, name)| string(name))
            .collect::<R<Vec<_>>>()?;
        let interfaces = if interface_names.is_empty() {
            String::new()
        } else {
            format!(" {} {}", if type_name == "interface" { "extends" } else { "implements" }, interface_names.join(", "))
        };
        output.write(format_args!("{label} [ <user> {modifier}{type_name} {declared}{parent}{interfaces} ] {{\n"))?;
        if let Some((file, start, end)) = origin {
            output.write(format_args!("  @@ {} {start}-{end}\n", file.display()))?;
        }

        let mut constants = Vec::new();
        let mut seen = HashSet::new();
        let mut owner = name;
        while let Some(class) = self.lookup_declared_type(owner) {
            for key in &class.constant_order {
                if seen.insert(key.clone()) && self.class_constant_owner(name, key).is_some_and(|found|
                    found.declared.eq_ignore_ascii_case(&class.declared))
                {
                    let access = class.modifiers.get(key).map_or("public", |modifiers| modifiers.visibility());
                    let final_ = class.modifiers.get(key).is_some_and(|modifiers| modifiers.is_final());
                    constants.push((owner.to_owned(), key.clone(), access, final_));
                }
            }
            owner = &class.base;
        }
        output.write(format_args!("\n  - Constants [{}] {{\n", constants.len()))?;
        for (owner, key, visibility, final_) in constants {
            let value = self.class_constant_value(&owner, &key)?;
            let kind = self.value_type(&value)?;
            let display = match &value {
                V::Array(_) => "Array".into(),
                V::Object(_) => format!("Object of class {kind}"),
                _ => string(&value)?,
            };
            let final_ = if final_ { "final " } else { "" };
            output.write(format_args!("    Constant [ {final_}{visibility} {kind} {key} ] {{ {display} }}\n"))?;
        }
        output.write(format_args!("  }}\n"))?;

        let declared = name.to_owned();
        let methods = self.export_methods(&declared);
        self.write_reflected_properties(&mut output, &declared, true)?;
        self.write_class_methods(&mut output, &declared, &methods, &interface_names, true)?;
        self.write_reflected_properties(&mut output, &declared, false)?;
        self.write_class_methods(&mut output, &declared, &methods, &interface_names, false)?;
        output.write(format_args!("}}\n"))?;
        self.finish_reflection_export(output)
    }

    fn finish_reflection_export(&mut self, output: Export) -> R<V> {
        self.work = self.work.checked_sub(output.0.len()).ok_or("reflection export work")?;
        text(&output.0)
    }

    fn export_methods(&self, class: &str) -> Vec<Rc<Function>> {
        let mut methods = Vec::new();
        let mut seen = HashSet::new();
        let mut owner = class;
        while let Some(declaration) = self.lookup_declared_type(owner) {
            for name in &declaration.method_order {
                let method = declaration.methods.get(name).or_else(|| declaration.signatures.get(name));
                if let Some(method) = method.filter(|method| owner.eq_ignore_ascii_case(class)
                    || method.visibility != "private")
                {
                    if seen.insert(name) { methods.push(method.clone()); }
                }
            }
            owner = &declaration.base;
        }
        methods
    }

    fn write_class_methods(
        &mut self, output: &mut Export, class: &str, methods: &[Rc<Function>],
        interfaces: &[String], static_: bool,
    ) -> R<()> {
        let section = if static_ { "Static methods" } else { "Methods" };
        let own = |fun: &&Rc<Function>| fun.ctx.static_function == static_;
        output.write(format_args!("\n  - {section} [{}] {{\n", methods.iter().filter(own).count()))?;
        for (index, function) in methods.iter().filter(own).enumerate() {
            if index != 0 { output.write(format_args!("\n"))?; }
            let name = function.ctx.exposed_function_name().to_ascii_lowercase();
            let prototype = interfaces.iter().rev().find(|interface|
                self.lookup_declared_type(interface).is_some_and(|parent|
                    parent.signatures.contains_key(&name) || parent.methods.contains_key(&name)));
            self.write_reflected_method(output, "    ", class, prototype.map(String::as_str), function)?;
        }
        output.write(format_args!("  }}\n"))
    }

    fn write_reflected_method(
        &mut self, output: &mut Export, indent: &str, subject: &str,
        prototype: Option<&str>, function: &Function,
    ) -> R<()> {
        let ctx = &function.ctx;
        let inherits = if subject.eq_ignore_ascii_case(&ctx.class) { String::new() } else { format!(", inherits {}", ctx.class) };
        let prototype = prototype.map_or_else(String::new, |prototype| format!(", prototype {prototype}"));
        let name = ctx.exposed_function_name();
        let role = match name.to_ascii_lowercase().as_str() {
            "__construct" => ", ctor",
            "__destruct" => ", dtor",
            _ => "",
        };
        let static_ = if ctx.static_function { "static " } else { "" };
        let final_ = if ctx.final_function { "final " } else { "" };
        let abstract_ = if self.lookup_declared_type(&ctx.class).is_some_and(|class|
            class.signatures.contains_key(&name.to_ascii_lowercase())) { "abstract " } else { "" };
        output.write(format_args!(
            "{indent}Method [ <user{inherits}{prototype}{role}> {abstract_}{final_}{} {static_}method {name} ] {{\n",
            function.visibility
        ))?;
        let content = format!("{indent}  ");
        self.write_reflected_source(output, &content, ctx)?;
        self.write_reflected_signature(output, &content, function)?;
        output.write(format_args!("{indent}}}\n"))
    }

    fn write_reflected_source(&self, output: &mut Export, indent: &str, context: &Context) -> R<()> {
        if let Some(start) = context.declaration_line {
            let end = context.closing_line.unwrap_or(start);
            output.write(format_args!("{indent}@@ {} {start} - {end}\n", context.file.display()))?;
        }
        Ok(())
    }

    fn write_reflected_signature(&mut self, output: &mut Export, indent: &str, function: &Function) -> R<()> {
        let slots = function.params.slots();
        if slots.is_empty() && function.result_contract.is_none() {
            return Ok(());
        }
        output.write(format_args!("\n{indent}- Parameters [{}] {{\n", slots.len()))?;
        for (index, slot) in slots.iter().enumerate() {
            let optional = slot.variadic || slot.default.is_some() &&
                slots[index..].iter().all(|later| later.default.is_some() || later.variadic);
            let requirement = if optional { "optional" } else { "required" };
            let ty = slot.contract.as_ref().map_or_else(String::new, |contract| format!("{} ",
                super::reflection_types::ReflectedType::for_contract(contract, &function.ctx).render()));
            let ampersand = if slot.by_reference { "&" } else { "" };
            let variadic = if slot.variadic { "..." } else { "" };
            let name = function.params[slot.name.ok_or("reflection parameter name")?].s();
            let default = if let Some(range) = slot.default.as_ref().filter(|_| optional) {
                let mut frame = Frame { ctx: function.ctx.clone(), ..Frame::default() };
                let value = self.eval(&mut frame, &function.params[range.clone()])?;
                format!(" = {}", self.export_value(&value, 0)?)
            } else {
                String::new()
            };
            output.write(format_args!(
                "{indent}  Parameter #{index} [ <{requirement}> {ty}{ampersand}{variadic}{name}{default} ]\n"
            ))?;
        }
        output.write(format_args!("{indent}}}\n"))?;
        if let Some(contract) = function.result_contract.as_deref() {
            let ty = match contract {
                call_types::ResultContract::Void => "void".into(),
                call_types::ResultContract::Never => "never".into(),
                call_types::ResultContract::Value(contract) =>
                    super::reflection_types::ReflectedType::for_contract(contract, &function.ctx).render(),
            };
            output.write(format_args!("{indent}- Return [ {ty} ]\n"))?;
        }
        Ok(())
    }

    fn write_reflected_properties(&mut self, output: &mut Export, subject: &str, static_: bool) -> R<()> {
        let mut owner = subject;
        let mut seen = HashSet::new();
        let mut members = Vec::new();
        while let Some(class) = self.lookup_declared_type(owner) {
            let names = if static_ { &class.static_order } else { &class.field_order };
            for name in names {
                let access = class.visibility.get(name).map_or("public", String::as_str);
                if (!owner.eq_ignore_ascii_case(subject) && access == "private") || !seen.insert(name) {
                    continue;
                }
                let ty = class.field_types.get(name).map_or_else(String::new, |name| format!("{name} "));
                let initial = if static_ {
                    class.static_defaults.get(name).or_else(|| class.statics.get(name))
                } else {
                    class.fields.get(name).filter(|_| !class.no_field_default.contains(name) || ty.is_empty())
                };
                members.push((name.to_owned(), access.to_owned(), ty, initial.map(V::share)));
            }
            owner = &class.base;
        }
        let heading = if static_ { "Static properties" } else { "Properties" };
        let modifier = if static_ { "static " } else { "" };
        output.write(format_args!("\n  - {heading} [{}] {{\n", members.len()))?;
        for (name, access, ty, value) in members {
            let default = if let Some(value) = value.filter(|value| !matches!(value, V::Undefined)) {
                format!(" = {}", self.export_value(&value, 0)?)
            } else { String::new() };
            output.write(format_args!("    Property [ {access} {modifier}{ty}${name}{default} ]\n"))?;
        }
        output.write(format_args!("  }}\n"))
    }
}
