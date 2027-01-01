//! Callable type contracts are prepared from immutable signatures. Parameter
//! coercion follows the caller, while return coercion follows the declaration.
use super::*;

#[derive(Clone)]
pub(super) struct Contract {
    pub(super) groups: Vec<Vec<String>>,
}

impl Contract {
    pub(super) fn read(signature: &Tokens, implicit_null: bool) -> Option<Self> {
        let first = signature.iter().position(|token| {
            !matches!(
                token.s(),
                "[" | "public" | "protected" | "private" | "readonly"
                    | "abstract" | "final"
            ) && !token.body().first().is_some_and(|inner| inner.s() == "set")
        })?;
        let tokens = &signature[first..];
        let nullable = s(tokens, 0) == "?";
        let mut groups = Vec::new();
        for clause in tokens[usize::from(nullable)..].split(|token| token.s() == "|") {
            let inner = if clause.len() == 1 && s(clause, 0) == "(" {
                clause[0].body()
            } else {
                clause
            };
            let atoms: Vec<_> = inner
                .split(|token| token.s() == "&")
                .map(spelling)
                .collect();
            if atoms.iter().any(String::is_empty) {
                return None;
            }
            groups.push(atoms);
        }
        if (nullable || implicit_null)
            && !groups.iter().any(|g| matches!(g.as_slice(), [ty] if ty.eq_ignore_ascii_case("mixed") || ty.eq_ignore_ascii_case("null")))
        {
            groups.push(vec!["null".into()]);
        }
        Some(Self { groups })
    }

    pub(super) fn normalized_type(&self, scope: &Context, class: &str, parent: &str) -> Vec<Vec<String>> {
        let mut groups: Vec<_> = self.groups.iter().map(|group| {
            let mut atoms: Vec<_> = group.iter().map(|ty| {
                let lower = ty.to_ascii_lowercase();
                match lower.as_str() {
                    "self" => class.to_ascii_lowercase(),
                    "parent" => parent.to_ascii_lowercase(),
                    _ if scalar(&lower) => lower,
                    _ => scope.resolve(ty).to_ascii_lowercase(),
                }
            }).collect();
            atoms.sort_unstable();
            atoms
        }).collect();
        groups.sort_unstable();
        groups
    }

    pub(super) fn permits(&self, ty: &str) -> bool {
        self.groups
            .iter()
            .any(|group| matches!(group.as_slice(), [atom] if atom.eq_ignore_ascii_case(ty)))
    }
}

#[derive(Clone)]
pub(super) enum ResultContract {
    Value(Contract),
    Void,
    Never,
}

impl ResultContract {
    pub(super) fn read(signature_tail: &Tokens) -> Option<Self> {
        let position = seek(signature_tail, ":").ok()?;
        let result = &signature_tail[position + 1..];
        if result.len() == 1 && s(result, 0).eq_ignore_ascii_case("void") {
            Some(Self::Void)
        } else if result.len() == 1 && s(result, 0).eq_ignore_ascii_case("never") {
            Some(Self::Never)
        } else {
            Contract::read(result, false).map(Self::Value)
        }
    }
}

pub(super) fn invalid_return(
    contract: &ResultContract,
    code: &Tokens,
) -> Option<(u32, &'static str)> {
    let mut position = 0;
    while position < code.len() {
        let word = s(code, position);
        if matches!(word, "function" | "class" | "trait" | "interface") {
            if let Ok(end) = seek(&code[position..], "{") {
                position += end + 1;
                continue;
            }
        }
        if word == "return" {
            let line = code[position].source_line().unwrap_or(1);
            if matches!(contract, ResultContract::Void)
                && !matches!(s(code, position + 1), "" | ";")
            {
                return Some((line, "A void function must not return a value"));
            }
            if matches!(contract, ResultContract::Never) {
                return Some((line, "A never-returning function must not return"));
            }
        }
        if word == "{" {
            if let Some(result) = invalid_return(contract, code[position].body()) {
                return Some(result);
            }
        }
        position += 1;
    }
    None
}

fn scalar(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "int"
            | "float"
            | "string"
            | "bool"
            | "true"
            | "false"
            | "array"
            | "object"
            | "iterable"
            | "callable"
            | "null"
            | "mixed"
    )
}

impl Request {
    pub(super) fn scoped_type(&self, scope: &Context, ty: &str) -> String {
        if scalar(ty) {
            ty.to_ascii_lowercase()
        } else if ty.eq_ignore_ascii_case("parent") {
            self.classes
                .get(&scope.class.to_ascii_lowercase())
                .map_or_else(|| ty.into(), |class| class.base.clone())
        } else {
            scope.resolve(ty)
        }
    }

    pub(super) fn value_type(&self, value: &V) -> R<String> {
        Ok(match value {
            V::Int(_) => "int".into(),
            V::Float(_) => "float".into(),
            V::Bool(_) => "bool".into(),
            V::Null | V::Undefined => "null".into(),
            V::Object(object) if self.streams.contains_key(object) => "resource".into(),
            V::Object(_) => self.object_class(value)?,
            value => value.kind().into(),
        })
    }

    pub(super) fn call_diagnostic_type(&self, value: &V) -> R<String> {
        match value {
            V::Bool(true) => Ok("true".into()),
            V::Bool(false) => Ok("false".into()),
            _ => self.value_type(value),
        }
    }

    fn exact_parameter(&self, scope: &Context, expected: &str, value: &V) -> bool {
        match (expected.to_ascii_lowercase().as_str(), value) {
            ("mixed", _)
            | ("int", V::Int(_))
            | ("float", V::Float(_))
            | ("string", V::Bytes(_))
            | ("bool", V::Bool(_))
            | ("false", V::Bool(false))
            | ("true", V::Bool(true))
            | ("array" | "iterable", V::Array(_))
            | ("null", V::Null) => true,
            ("object", V::Object(id)) => !self.streams.contains_key(id),
            ("callable", _) => self.callable(value),
            ("iterable", V::Object(_)) => self
                .object_class(value)
                .is_ok_and(|class| self.is_a(&class, "Traversable")),
            (_, V::Object(_)) if !scalar(expected) => self
                .object_class(value)
                .is_ok_and(|class| self.is_a(&class, &self.scoped_type(scope, expected))),
            _ => false,
        }
    }

    pub(super) fn parameter_label(&self, contract: &Contract, scope: &Context) -> String {
        let reflected = super::reflection_types::ReflectedType::for_contract(contract, scope);
        if !scope.property.is_empty() {
            return reflected.render();
        }
        reflected.render_with(&|name| {
            let resolved = match name {
                "iterable" => return "Traversable|array".into(),
                "static" if !scope.called.is_empty() => &scope.called,
                "self" if !scope.class.is_empty() => &scope.class,
                "parent" => return self.scoped_type(scope, name),
                _ => name,
            };
            anonymous_classes::display(resolved).unwrap_or(resolved).to_owned()
        })
    }

    pub(super) fn coerce_call_value(
        &mut self,
        scope: &Context,
        contract: &Contract,
        value: &V,
        strict: bool,
    ) -> R<Option<V>> {
        let original = self
            .heap
            .dereference(value)
            .map_err(|_| "parameter reference")?;
        for group in &contract.groups {
            if !group.is_empty()
                && group
                    .iter()
                    .all(|atom| self.exact_parameter(scope, atom, original))
            {
                return Ok(Some(value.share()));
            }
        }
        let original = original.share();
        let allowed: Vec<_> = ["int", "float", "string", "bool"]
            .into_iter()
            .filter(|kind| contract.permits(kind))
            .collect();
        let conversion = if let V::Int(number) = original {
            if allowed.contains(&"float") && (strict || !allowed.contains(&"int")) {
                Some(V::Float(number as f64))
            } else if !strict {
                self.convert_field_scalar(&allowed, &original)?
            } else {
                None
            }
        } else if !strict {
            if allowed.contains(&"int") && !allowed.contains(&"float") && matches!(original, V::Bytes(_)) {
                if let Ok(value) = super::super::integer_coercion::parameter(&original, OUTPUT_LIMIT) {
                    Some(V::Int(value))
                } else {
                    self.convert_field_scalar(&allowed, &original)?
                }
            } else {
                self.convert_field_scalar(&allowed, &original)?
            }
        } else {
            None
        };
        if let Some(converted) = conversion {
            if let V::Reference(id) = value {
                self.assign_tracked_reference(*id,&converted)?;
                return Ok(Some(value.share()));
            }
            return Ok(Some(converted));
        }
        Ok(None)
    }

    pub(super) fn check_result(
        &mut self,
        scope: &Context,
        contract: &ResultContract,
        returned: Option<V>,
    ) -> R<V> {
        match contract {
            ResultContract::Void => {
                if returned
                    .as_ref()
                    .is_none_or(|value| matches!(value, V::Null))
                {
                    return Ok(V::Null);
                }
                return self
                    .composition_error(
                        scope,
                        self.call_trace.current_line(),
                        "A void function must not return a value".into(),
                    )
                    .map(|()| V::Null);
            }
            ResultContract::Never => {
                let callable = if scope.class.is_empty() {
                    "function"
                } else {
                    "method"
                };
                let name = self.call_trace.callable_label(scope);
                let message = if returned.is_none() {
                    format!("{name}(): never-returning {callable} must not implicitly return")
                } else {
                    format!("{name}(): never-returning {callable} must not return")
                };
                return self.native_exception("TypeError", message);
            }
            ResultContract::Value(contract) => {
                if returned.is_none() && contract.permits("mixed") {
                    return Ok(V::Null);
                }
                if let Some(value) = &returned {
                    let strict = self.call_trace.scope_strict(scope);
                    if let Some(admitted) =
                        self.coerce_call_value(scope, contract, value, strict)?
                    {
                        return Ok(admitted);
                    }
                }
                let expected = self.parameter_label(contract, scope);
                let received = match returned.as_ref() {
                    None => "none".into(),
                    Some(value) => self.call_diagnostic_type(
                        self.heap
                            .dereference(value)
                            .map_err(|_| "return reference")?,
                    )?,
                };
                let name = self.call_trace.callable_label(scope);
                self.native_exception(
                    "TypeError",
                    format!(
                        "{name}(): Return value must be of type {expected}, {received} returned"
                    ),
                )
            }
        }
    }

    pub(super) fn check_parameter(
        &mut self,
        frame: &Frame,
        contract: &Contract,
        name: &str,
        index: usize,
        value: V,
        strict: bool,
    ) -> R<V> {
        let scope = &frame.ctx;
        if contract.permits("callable") {
            let original = self.heap.dereference(&value).map_err(|_| "parameter reference")?.share();
            let accepts_another_type = contract.groups.iter().any(|group| {
                !group.is_empty() && !group.iter().any(|atom| atom.eq_ignore_ascii_case("callable"))
                    && group.iter().all(|atom| self.exact_parameter(scope, atom, &original))
            });
            if !accepts_another_type && callback_contracts::uses_explicit_scope(&original)
                && self.scoped_callable(frame, &original, scope.declaration_line)?
            {
                return Ok(value);
            }
        }
        if let Some(admitted) = self.coerce_call_value(scope, contract, &value, strict)? {
            if let (V::Float(number), V::Int(_)) = (&value, &admitted) {
                if number.fract() != 0.0 {
                    let frame = Frame { ctx: scope.clone(), ..Frame::default() };
                    let label = string(&value)?;
                    self.unit_deprecation_at(&frame, scope.declaration_line, &format!(
                        "Implicit conversion from float {label} to int loses precision"
                    ))?;
                }
            }
            return Ok(admitted);
        }
        let expected = self.parameter_label(contract, scope);
        let current = self
            .heap
            .dereference(&value)
            .map_err(|_| "parameter reference")?;
        let actual = self.call_diagnostic_type(current)?;
        let call = self.call_trace.caller_label();
        let suffix = call.map_or(String::new(), |(file, line)| {
            format!(", called in {file} on line {line}")
        });
        let name_for_error = anonymous_classes::display(&scope.class)
            .map_or_else(|| self.call_trace.callable_label(scope), str::to_owned);
        let parameter = if name.is_empty() { String::new() } else { format!(" ({name})") };
        self.parameter_error(scope,"TypeError",format!(
            "{name_for_error}(): Argument #{}{parameter} must be of type {expected}, {actual} given{suffix}",
            index + 1,
        ))
    }

    pub(super) fn missing_parameter<T>(
        &mut self,
        scope: &Context,
        input: usize,
        required: usize,
        parameters: usize,
    ) -> R<T> {
        let expected = if parameters == required {
            "exactly"
        } else {
            "at least"
        };
        let suffix = self
            .call_trace
            .caller_label()
            .map_or(String::new(), |(file, line)| {
                format!(" in {file} on line {line}")
            });
        self.parameter_error(scope, "ArgumentCountError", format!(
            "Too few arguments to function {}(), {input} passed{suffix} and {expected} {required} expected",
            scope.method,
        ))
    }

    fn parameter_error<T>(&mut self, scope: &Context, class: &str, message: String) -> R<T> {
        let previous = self.call_trace.definition(scope);
        let result = self.native_exception(class, message);
        self.call_trace.site = previous;
        result
    }
}
