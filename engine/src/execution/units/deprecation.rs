//! Deprecated declarations are checked at use time. Attribute arguments use
//! the scope in which they were written, including class constant lookup.
use super::*;

#[derive(Default)]
pub(super) struct Message {
    text: Option<String>,
    since: Option<String>,
}

impl Message {
    fn append_to(self, mut result: String) -> String {
        if let Some(since) = self.since {
            result.push_str(" since ");
            result.push_str(&since);
        }
        if let Some(message) = self.text {
            result.push_str(", ");
            result.push_str(&message);
        }
        result
    }
}

pub(super) fn declaration(groups: &Tokens, scope: &Context) -> Option<Code> {
    super::reflection_attributes::attributes(groups, scope)
        .find(|(name, _)| name.eq_ignore_ascii_case("Deprecated"))
        .map(|(_, args)| Rc::from(args))
}

impl Request {
    pub(super) fn deprecate_callable(&mut self, scope: &Context, name: Option<&str>) -> R<()> {
        let Some(arguments) = &scope.deprecated else {
            return Ok(());
        };
        let name = if let Some(name) = name {
            format!("Method {}::{name}()", scope.class)
        } else if scope.class.is_empty() || scope.function.ends_with("{closure}") {
            format!("Function {}()", self.call_trace.callable_label(scope))
        } else {
            format!("Method {}()", scope.method)
        };
        self.emit_deprecated(scope, arguments, name)
    }

    pub(super) fn deprecated_constant(&mut self, owner: &str, name: &str) -> R<()> {
        let attrs = self
            .classes
            .get(owner)
            .and_then(|class| class.constant_attributes.get(name))
            .cloned();
        let Some(attrs) = attrs else {
            return Ok(());
        };
        if let Some(args) = declaration(&attrs.groups, &attrs.scope) {
            let case = self.classes.get(owner).is_some_and(|class| class.cases.iter().any(|case| case == name));
            let kind = if case { "Enum case" } else { "Constant" };
            let name = format!("{kind} {}::{name}", attrs.scope.class);
            self.emit_deprecated(&attrs.scope, &args, name)?;
        }
        Ok(())
    }

    fn emit_deprecated(&mut self, scope: &Context, arguments: &Tokens, name: String) -> R<()> {
        if !self.active_deprecations.insert(name.clone()) {
            return Ok(());
        }
        let result = (|| {
            let values = self.attribute_values(arguments, scope)?;
            let parts = self.deprecation_parts(scope, values, None)?;
            let (frame, line) = self.call_trace.diagnostic_origin();
            self.unit_attribute_deprecation(
                &frame,
                Some(line),
                &parts.append_to(format!("{name} is deprecated")),
            )
        })();
        self.active_deprecations.remove(&name);
        result
    }

    pub(super) fn deprecation_parts(
        &mut self,
        scope: &Context,
        values: Vec<(Option<String>, V)>,
        receiver: Option<ObjectId>,
    ) -> R<Message> {
        let mut seen = [false; 2];
        let mut message = Message::default();
        for (position, (name, value)) in values.into_iter().enumerate() {
            let index = match name.as_deref() {
                Some("message") => 0,
                Some("since") => 1,
                Some(name) => return self.raise_error(format!("Unknown named parameter ${name}")),
                None if position < 2 => position,
                None => {
                    return self.native_exception(
                        "ArgumentCountError",
                        "Deprecated::__construct() expects at most 2 arguments".into(),
                    )
                }
            };
            let parameter = if index == 0 { "message" } else { "since" };
            if std::mem::replace(&mut seen[index], true) {
                return self.raise_error(format!(
                    "Named parameter ${parameter} overwrites previous argument"
                ));
            }
            let parsed = match value {
                V::Null => None,
                V::Bytes(_) => Some(string(&value)?),
                value
                    if !self.call_trace.scope_strict(scope)
                        && matches!(value, V::Int(_) | V::Float(_) | V::Bool(_)) =>
                {
                    Some(string(&value)?)
                }
                value => {
                    let kind = self.value_type(&value)?;
                    let mut constructor = Context::default();
                    constructor.class = "Deprecated".into();
                    constructor.function = "__construct".into();
                    constructor.method = "Deprecated::__construct".into();
                    self.call_trace
                        .enter(&constructor, receiver, Rc::from([value]))?;
                    let result = self.native_exception("TypeError",format!(
                        "Deprecated::__construct(): Argument #{} (${parameter}) must be of type ?string, {kind} given",index+1
                    ));
                    self.call_trace.leave();
                    return result;
                }
            };
            if index == 0 {
                message.text = parsed;
            } else {
                message.since = parsed;
            }
        }
        Ok(message)
    }

    pub(super) fn deprecated_object(
        &mut self,
        values: Vec<(Option<String>, V)>,
        scope: &Context,
    ) -> R<V> {
        let object = self.reflect("Deprecated", &[])?;
        let parts = self.deprecation_parts(scope, values, Some(object))?;
        for (name, value) in [("message", parts.text), ("since", parts.since)] {
            let value = value.as_deref().map(text).transpose()?.unwrap_or(V::Null);
            self.heap.set_property(object, &bytes(name)?, &value).map_err(|_| "deprecated attribute property")?;
        }
        Ok(V::Object(object))
    }
}
