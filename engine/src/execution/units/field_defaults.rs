//! Property defaults referring to constants resolve in declaration scope.
//! A failed resolution leaves the initializer available for a later retry.
use super::*;

#[derive(Clone)]
pub(super) struct FieldDefault {
    scope: Context,
    code: Code,
}

impl FieldDefault {
    pub(super) fn new(scope: &Context, code: &Tokens) -> Self {
        Self { scope: scope.clone(), code: Rc::from(code) }
    }

    pub(super) fn rebind(&self, destination: &Context) -> Self {
        let mut scope = self.scope.clone();
        scope.class = destination.class.clone();
        scope.called = destination.called.clone();
        Self { scope, code: self.code.clone() }
    }
}

pub(super) fn needs_link(code: &Tokens) -> bool {
    code.iter().any(|token| {
        let text = token.s();
        text == "::" || (text.as_bytes().first().is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_')
            && !["null", "true", "false", "array"].iter().any(|word| text.eq_ignore_ascii_case(word)))
            || needs_link(token.body())
    })
}

impl Request {
    pub(super) fn initialize_field_defaults(&mut self, class: &str) -> R<()> {
        let mut chain = Vec::new();
        let mut owner = class;
        while let Some(declaration) = self.lookup_declared_type(owner) {
            if !declaration.field_defaults.is_empty() {
                let entries = declaration.field_order.iter()
                    .filter(|field| declaration.field_defaults.contains_key(*field))
                    .map(|field| (declaration.declared.to_ascii_lowercase(), field.clone()))
                    .collect::<Vec<_>>();
                chain.push(entries);
            }
            owner = &declaration.base;
        }
        for (owner, field) in chain.into_iter().rev().flatten() {
            self.initialize_field_default(owner, field)?;
        }
        Ok(())
    }

    fn initialize_field_default(&mut self, class: String, field: String) -> R<()> {
        let Some(default) = self.classes.get(&class).and_then(|owner| owner.field_defaults.get(&field)).cloned()
        else { return Ok(()) };
        let key = (class, field, self.classes.len());
        // An autoloader may publish the previously missing class, enabling
        // re-entry for the same initializer. Unchanged declarations cannot
        // resolve a recursive lookup, so retain the bounded cycle check.
        if self.resolving_field_defaults.len() >= 32 || self.resolving_field_defaults.contains(&key) {
            return self.raise_error(format!("Cannot resolve circular property default {}::${}", default.scope.class, key.1));
        }
        self.resolving_field_defaults.push(key.clone());
        let result = self.evaluate_field_default(&key.0, &key.1, default);
        self.resolving_field_defaults.pop();
        let value = result?;
        let declaration = self.classes.get_mut(&key.0).ok_or("property default owner")?;
        declaration.fields.insert(key.1.clone(), value);
        declaration.field_defaults.remove(&key.1);
        Ok(())
    }

    fn evaluate_field_default(&mut self, class: &str, field: &str, default: FieldDefault) -> R<V> {
        let mut context = default.scope;
        context.method = "[constant expression]".into();
        context.function = context.method.clone();
        let mut frame = Frame { ctx: context, ..Frame::default() };
        let original = self.call_trace.site;
        self.call_trace.enter(&frame.ctx, None, Rc::from([]))?;
        let value = self.eval(&mut frame, &default.code);
        self.call_trace.leave();
        self.call_trace.site = original;
        let value = value?;
        let Some((contract, scope)) = self.classes.get(class)
            .and_then(|owner| owner.field_contracts.get(field)).cloned()
        else { return Ok(value) };
        match self.coerce_call_value(&scope, &contract, &value, true)? {
            Some(admitted) => Ok(admitted),
            None => {
                let actual = self.value_type(&value)?;
                let name = scope.class.as_str();
                let expected = super::reflection_types::ReflectedType::for_contract(&contract, &scope).render();
                self.native_exception("TypeError", format!("Cannot assign {actual} to property {name}::${field} of type {expected}"))
            }
        }
    }
}
