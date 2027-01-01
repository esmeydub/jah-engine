//! Native date method contracts used for inheritance and return diagnostics.
use super::{signature::Signature, Class, Context, Request, Settings, R};

type Parameter = (&'static str, &'static str, Option<&'static str>);

const TIME: &[Parameter] = &[
    ("hour", "int", None),
    ("minute", "int", None),
    ("second", "int", Some("0")),
    ("microsecond", "int", Some("0")),
];
const FORMAT: &[Parameter] = &[
    ("format", "string", None),
    ("datetime", "string", None),
    ("timezone", "?DateTimeZone", Some("null")),
];
const IDENTIFIERS: &[Parameter] = &[
    ("timezoneGroup", "int", Some("DateTimeZone::ALL")),
    ("countryCode", "?string", Some("null")),
];
const TRANSITIONS: &[Parameter] = &[
    ("timestampBegin", "int", Some("PHP_INT_MIN")),
    ("timestampEnd", "int", Some("PHP_INT_MAX")),
];
const DIFF: &[Parameter] = &[
    ("targetObject", "DateTimeInterface", None),
    ("absolute", "bool", Some("false")),
];
const MODIFY: &[Parameter] = &[("modifier", "string", None)];

struct Method {
    owner: &'static str,
    name: &'static str,
    result: &'static str,
    parameters: &'static [Parameter],
    static_: bool,
}

fn native_method(class: &str, name: &str) -> Option<Method> {
    let class = match class.to_ascii_lowercase().as_str() {
        "datetime" => "DateTime",
        "datetimeimmutable" => "DateTimeImmutable",
        "datetimeinterface" => "DateTimeInterface",
        "datetimezone" => "DateTimeZone",
        _ => return None,
    };
    let (name, result, parameters, static_) = match (class, name) {
        ("DateTime" | "DateTimeImmutable", "settime") => ("setTime", class, TIME, false),
        ("DateTime", "createfromformat") => ("createFromFormat", "DateTime|false", FORMAT, true),
        ("DateTimeImmutable", "createfromformat") => ("createFromFormat", "DateTimeImmutable|false", FORMAT, true),
        ("DateTimeZone", "listidentifiers") => ("listIdentifiers", "array", IDENTIFIERS, true),
        ("DateTimeZone", "gettransitions") => ("getTransitions", "array|false", TRANSITIONS, false),
        ("DateTime" | "DateTimeImmutable" | "DateTimeInterface", "diff") => ("diff", "DateInterval", DIFF, false),
        ("DateTime" | "DateTimeImmutable", "modify") => ("modify", class, MODIFY, false),
        _ => return None,
    };
    Some(Method { owner: class, name, result, parameters, static_ })
}

pub(in crate::execution::units) fn native_date_constant(class: &str, name: &str) -> Option<i64> {
    if !class.eq_ignore_ascii_case("DateTimeZone") {
        return None;
    }
    Some(match name {
        "AFRICA" => 1,
        "AMERICA" => 2,
        "ANTARCTICA" => 4,
        "ARCTIC" => 8,
        "ASIA" => 16,
        "ATLANTIC" => 32,
        "AUSTRALIA" => 64,
        "EUROPE" => 128,
        "INDIAN" => 256,
        "PACIFIC" => 512,
        "UTC" => 1024,
        "ALL" => 2047,
        "ALL_WITH_BC" => 4095,
        "PER_COUNTRY" => 4096,
        _ => return None,
    })
}

impl Request {
    fn native_ancestor_method(&self, declaration: &Class, key: &str) -> Option<Method> {
        let mut parent = declaration.base.as_str();
        while let Some(base) = self.lookup_declared_type(parent) {
            if base.methods.contains_key(key) {
                // The nearest user declaration is checked by ordinary composition.
                return None;
            }
            parent = &base.base;
        }
        native_method(parent, key).or_else(|| declaration.interfaces.iter()
            .find_map(|owner| native_method(owner, key)))
    }

    pub(in crate::execution::units::contracts) fn check_native_overrides(
        &mut self, context: &Context, declaration: &Class, line: u32,
    ) -> R<()> {
        for key in &declaration.method_order {
            let Some(function) = declaration.methods.get(key).or_else(|| declaration.signatures.get(key)) else { continue };
            let Some(method) = self.native_ancestor_method(declaration, key) else { continue };
            let Some(child) = Signature::parse(function, declaration) else { continue };
            let base = Signature::native(method.owner, method.name, method.result, method.parameters);
            let native = Class { declared: method.owner.into(), ..Class::default() };
            let line = function.ctx.declaration_line.unwrap_or(line);
            if function.visibility != "public" {
                return self.composition_error(context, line, format!(
                    "Access level to {}::{}() must be public (as in class {})",
                    declaration.declared, function.ctx.function, method.owner,
                ));
            }
            if function.ctx.static_function != method.static_ {
                let (from, to) = if method.static_ { ("static", "non static") } else { ("non static", "static") };
                return self.composition_error(context, line, format!(
                    "Cannot make {from} method {}::{}() {to} in class {}",
                    method.owner, method.name, declaration.declared,
                ));
            }
            if child.accepts_parameters(self, &base, declaration, &native, &mut None) == Some(false) {
                return self.composition_error(context, line, format!(
                    "Declaration of {} must be compatible with {}", child.render(false), base.render(false),
                ));
            }
            if child.accepts_result(self, &base, declaration, &native, &mut None) == Some(false)
                && !super::super::reflection_attributes::attributes(&function.attributes, &function.ctx)
                    .any(|(name, _)| name.eq_ignore_ascii_case("ReturnTypeWillChange"))
            {
                self.declaration_message(context, line, Settings::E_DEPRECATED, format!(
                    "Return type of {} should either be compatible with {}, or the #[\\ReturnTypeWillChange] attribute should be used to temporarily suppress the notice",
                    child.render(false), base.render(false),
                ))?;
            }
        }
        Ok(())
    }
}
