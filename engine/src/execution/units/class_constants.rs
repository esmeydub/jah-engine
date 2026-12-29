//! Typed class constants retain declaration scope until their value is resolved.
use super::*;

#[derive(Clone)]
pub(super) struct TypedConstant {
    pub(super) contract: call_types::Contract,
    scope: Context,
    expression: Option<Code>,
    position: u32,
}

fn simple_constant_reference(tokens: &Tokens) -> bool {
    let name = |token: &T| {
        let word = token.s().trim_start_matches('\\');
        !word.is_empty() && word.split('\\').all(|part| {
            part.as_bytes().first().is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_')
                && part.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        })
    };
    match tokens {
        [token] => name(token) && !matches!(token.s().to_ascii_lowercase().as_str(), "null" | "true" | "false"),
        [class, separator, constant] => name(class) && separator.s() == "::" && name(constant),
        _ => false,
    }
}

impl Request {
    pub(super) fn typed_constant_value(
        &mut self, frame: &mut Frame, class: &mut Class, name: &str,
        signature: &Tokens, expression: &Tokens,
    ) -> R<V> {
        let contract = call_types::Contract::read(signature, false).ok_or("class constant type")?;
        let line = signature[0].source_line().unwrap_or(1);
        let scope = &frame.ctx;
        let description = spelling(signature);
        if contract.groups.iter().flatten().any(|atom|
            matches!(atom.to_ascii_lowercase().as_str(), "callable" | "void" | "never"))
        {
            let message = format!("Class constant {}::{name} cannot have type {description}", scope.class);
            self.composition_error(scope, line, message)?;
        }
        let deferred = simple_constant_reference(expression).then(|| Rc::from(expression));
        let value = if deferred.is_some() {
            V::Undefined
        } else {
            let value = self.eval(frame, expression)?;
            self.validate_constant_value(&frame.ctx, &contract, name, value, Some(line))?
        };
        class.typed_constants.insert(name.into(), TypedConstant {
            contract, scope: frame.ctx.clone(), expression: deferred, position: signature[0].pos,
        });
        Ok(value)
    }

    fn validate_constant_value(
        &mut self, scope: &Context, contract: &call_types::Contract, name: &str, value: V,
        declaration_line: Option<u32>,
    ) -> R<V> {
        if let Some(value) = self.coerce_call_value(scope, contract, &value, true)? {
            return Ok(value);
        }
        let actual = self.call_diagnostic_type(&value)?;
        let expected = super::reflection_types::ReflectedType::for_contract(contract, scope).render();
        let target = format!("class constant {}::{name} of type {expected}", scope.class);
        if let Some(line) = declaration_line {
            self.composition_error(scope, line, format!("Cannot use {actual} as value for {target}"))?;
            return Err("invalid class constant declaration".into());
        }
        self.native_exception("TypeError", format!("Cannot assign {actual} to {target}"))
    }

    pub(super) fn class_constant_value(&mut self, owner: &str, key: &str) -> R<V> {
        let id = owner.to_ascii_lowercase();
        let class = self.classes.get(&id).ok_or("class constant owner")?;
        if class.enum_values.contains_key(key) {
            self.validate_backed_enum(&id)?;
            return self.realize_enum_case(&id, key);
        }
        if let Some(value) = class.constants.get(key).filter(|value| !matches!(value, V::Undefined)) {
            return Ok(value.share());
        }
        let item = class.typed_constants.get(key).cloned().ok_or("unknown class constant")?;
        let initializer = item.expression.ok_or("missing class constant initializer")?;
        let active = (id.clone(), key.to_owned());
        if self.resolving_constants.len() >= 32 || self.resolving_constants.contains(&active) {
            return self.raise_error(format!("Cannot declare self-referencing constant {}::{key}", item.scope.class));
        }
        self.resolving_constants.push(active);
        let mut frame = Frame { ctx: item.scope.clone(), ..Default::default() };
        let result = self.eval(&mut frame, &initializer).and_then(|value|
            self.validate_constant_value(&item.scope, &item.contract, key, value, None));
        self.resolving_constants.pop();
        let value = result?;
        let class = self.classes.get_mut(&id).ok_or("class constant owner")?;
        class.constants.insert(key.to_owned(), value.share());
        Ok(value)
    }

    pub(super) fn initialize_class_constants(&mut self, name: &str) -> R<()> {
        let mut current = name.to_ascii_lowercase();
        while let Some(class) = self.classes.get(&current) {
            let base = class.base.to_ascii_lowercase();
            let mut pending: Vec<_> = class.typed_constants.iter()
                .filter(|(key, item)| item.expression.is_some()
                    && matches!(class.constants.get(*key), Some(V::Undefined))
                    && self.class_constant_owner(name, key).is_some_and(|owner|
                        owner.declared.eq_ignore_ascii_case(&class.declared)))
                .map(|(key, item)| (item.position, key.clone())).collect();
            pending.sort_unstable();
            for (_, key) in pending {
                self.class_constant_value(&current, &key)?;
            }
            current = base;
        }
        Ok(())
    }

    pub(super) fn reflected_constant_type(&mut self, owner: &str, name: &str, check_only: bool) -> R<V> {
        let declared = self.classes.get(&owner.to_ascii_lowercase())
            .and_then(|class| class.typed_constants.get(name));
        if check_only {
            return Ok(V::Bool(declared.is_some()));
        }
        match declared {
            Some(item) => self.allocate_reflected_type(
                super::reflection_types::ReflectedType::for_contract(&item.contract, &item.scope),
            ),
            None => Ok(V::Null),
        }
    }
}
