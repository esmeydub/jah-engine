//! Declaration metadata belongs to the request. Reflection evaluates arguments
//! in the lexical scope that declared the attribute, independently of its caller.
use super::*;

pub(super) const CLASS: i64 = 1;
pub(super) const FUNCTION: i64 = 2;
pub(super) const METHOD: i64 = 4;
pub(super) const PROPERTY: i64 = 8;
pub(super) const CLASS_CONSTANT: i64 = 16;
pub(super) const PARAMETER: i64 = 32;
const ALL: i64 = 63;
const REPEATABLE: i64 = 64;

pub(super) fn class_flag(class: &str, constant: &str) -> Option<i64> {
    if !class.eq_ignore_ascii_case("Attribute") {
        return None;
    }
    Some(match constant {
        "TARGET_CLASS" => CLASS,
        "TARGET_FUNCTION" => FUNCTION,
        "TARGET_METHOD" => METHOD,
        "TARGET_PROPERTY" => PROPERTY,
        "TARGET_CLASS_CONSTANT" => CLASS_CONSTANT,
        "TARGET_PARAMETER" => PARAMETER,
        "TARGET_ALL" => ALL,
        "IS_REPEATABLE" => REPEATABLE,
        _ => return None,
    })
}

#[derive(Clone)]
pub(super) struct Declaration {
    pub(super) groups: Code,
    pub(super) scope: Context,
}

impl Declaration {
    pub(super) fn in_class(mut self, class: &str) -> Self {
        self.scope.class = class.to_owned();
        self.scope.called = class.to_owned();
        self
    }

    pub(super) fn read(tokens: &Tokens, scope: &Context) -> Option<Self> {
        let groups: Vec<_> = tokens
            .iter()
            .filter(|token| token.s() == "[")
            .cloned()
            .collect();
        (!groups.is_empty()).then(|| Self {
            groups: groups.into(),
            scope: scope.clone(),
        })
    }
}

#[derive(Clone)]
pub(super) struct Reflected {
    name: String,
    arguments: Code,
    scope: Context,
    target: i64,
    line: Option<u32>,
    repeated: bool,
    builtin_argument: Option<i64>,
}

pub(super) fn attributes<'a>(
    groups: &'a Tokens,
    scope: &'a Context,
) -> impl Iterator<Item = (String, &'a Tokens)> {
    located_attributes(groups, scope).map(|(name, args, _)| (name, args))
}

fn located_attributes<'a>(
    groups: &'a Tokens,
    scope: &'a Context,
) -> impl Iterator<Item = (String, &'a Tokens, Option<u32>)> {
    groups
        .iter()
        .filter(|t| t.s() == "[")
        .flat_map(move |group| {
            parts(group.body()).map(move |item| {
                let end = seek(item, "(").unwrap_or(item.len());
                let args = item.get(end).map_or(&[][..], |token| token.body());
                let position = item.first().unwrap_or(group).pos;
                (scope.resolve(&spelling(&item[..end])), args, Some(position))
            })
        })
}

impl Request {
    pub(super) fn declaration_attributes(
        &mut self,
        decl: Option<&Declaration>,
        args: &[V],
        target: i64,
    ) -> R<V> {
        match decl {
            Some(decl) => self.attributes(&decl.groups, &decl.scope, args, target),
            None => Ok(V::Array(self.array())),
        }
    }

    pub(super) fn attributes(
        &mut self,
        groups: &Tokens,
        scope: &Context,
        args: &[V],
        target: i64,
    ) -> R<V> {
        let all: Vec<_> = located_attributes(groups, scope).collect();
        let filter = args
            .first()
            .filter(|v| !matches!(v, V::Null))
            .map(string)
            .transpose()?;
        let flags = match args.get(1) {
            None | Some(V::Int(0)) => 0,
            Some(V::Int(2)) => 2,
            _ => {
                let reflector = match target {
                    FUNCTION | METHOD => "ReflectionFunctionAbstract",
                    PROPERTY => "ReflectionProperty",
                    CLASS_CONSTANT => "ReflectionClassConstant",
                    PARAMETER => "ReflectionParameter",
                    _ => "ReflectionClass",
                };
                return self.native_exception("ValueError", format!(
                    "{reflector}::getAttributes(): Argument #2 ($flags) must be a valid attribute filter flag"
                ));
            }
        };
        if flags == 2 {
            if let Some(filter) = &filter {
                self.ensure(filter)?;
            }
        }
        let mut occurrences = Map::new();
        for (name, _, _) in &all {
            *occurrences
                .entry(name.to_ascii_lowercase())
                .or_insert(0usize) += 1;
        }
        let mut out = self.array();
        for (name, arguments, line) in &all {
            if let Some(filter) = &filter {
                if !filter.eq_ignore_ascii_case(name)
                    && !(flags == 2 && self.is_a(name, filter))
                {
                    continue;
                }
            }
            let repeated = occurrences[&name.to_ascii_lowercase()] > 1;
            let id = self.reflect("ReflectionAttribute", &[("name", text(name)?)])?;
            self.reflected_attributes.insert(
                id,
                Reflected {
                    name: name.clone(),
                    arguments: arguments.to_vec().into(),
                    scope: scope.clone(),
                    target,
                    line: line.and_then(|position| self.call_trace.line_at(scope, position)),
                    repeated,
                    builtin_argument: None,
                },
            );
            out.append(V::Object(id)).map_err(|_| "attributes")?;
        }
        Ok(V::Array(out))
    }

    pub(super) fn reflected_attribute(&mut self, id: ObjectId, method: &str, args: &[V]) -> R<V> {
        let attr = self
            .reflected_attributes
            .get(&id)
            .cloned()
            .ok_or("uninitialized attribute")?;
        if !args.is_empty() {
            return Err(format!(
                "ReflectionAttribute::{method} expects no arguments"
            ));
        }
        match method.to_ascii_lowercase().as_str() {
            "getname" => text(&attr.name),
            "gettarget" => Ok(V::Int(attr.target)),
            "isrepeated" => Ok(V::Bool(attr.repeated)),
            "getarguments" => {
                if let Some(flag) = attr.builtin_argument {
                    return self.list(&[V::Int(flag)]);
                }
                let mut out = self.array();
                for (name, value) in self.attribute_values(&attr.arguments, &attr.scope)? {
                    match name {
                        Some(name) => out.set(Key::bytes(name.as_bytes()), value).map(|_| ()),
                        None => out.append(value).map(|_| ()),
                    }
                    .map_err(|_| "attribute arguments")?;
                }
                Ok(V::Array(out))
            }
            "newinstance" => {
                let mut native = Context::default();
                native.class = "ReflectionAttribute".into();
                native.function = "newInstance".into();
                let site = self.call_trace.site;
                self.call_trace.enter(&native, Some(id), Rc::from([]))?;
                let result = self.instantiate_attribute(attr);
                self.call_trace.leave();
                self.call_trace.site = site;
                result
            }
            _ => Err(format!("ReflectionAttribute::{method} unsupported")),
        }
    }

    pub(super) fn attribute_values(
        &mut self,
        arguments: &Tokens,
        scope: &Context,
    ) -> R<Vec<(Option<String>, V)>> {
        let mut frame = Frame {
            ctx: scope.clone(),
            ..Default::default()
        };
        let mut names = HashSet::new();
        let mut values = Vec::new();
        for argument in parts(arguments) {
            let (name, expression) = if s(argument, 1) == ":" {
                let name = s(argument, 0);
                if !names.insert(name) {
                    return self.raise_error(format!(
                        "Named parameter ${name} overwrites previous argument"
                    ));
                }
                (Some(name.to_owned()), &argument[2..])
            } else if names.is_empty() {
                (None, argument)
            } else {
                return self
                    .raise_error("Cannot use positional argument after named argument".into());
            };
            if !constant_expression(expression) {
                return self.raise_error("Constant expression contains invalid operations".into());
            }
            let value = match self.eval(&mut frame, expression) {
                Err(error) if self.thrown.is_none() => {
                    if let Some(class) = error.strip_prefix("class unavailable ") {
                        return self.raise_error(format!("Class \"{class}\" not found"));
                    }
                    return Err(error);
                }
                result => result?,
            };
            values.push((name, value));
        }
        Ok(values)
    }

    pub(super) fn attribute_marker_reflection(&mut self, args: &[V]) -> R<V> {
        if let Some(filter) = args.first().filter(|v| !matches!(v, V::Null)) {
            if !string(filter)?.eq_ignore_ascii_case("Attribute") {
                return Ok(V::Array(self.array()));
            }
        }
        let id = self.reflect("ReflectionAttribute", &[("name", text("Attribute")?)])?;
        self.reflected_attributes.insert(
            id,
            Reflected {
                name: "Attribute".into(),
                arguments: Code::default(),
                scope: Context::default(),
                target: CLASS,
                line: None,
                repeated: false,
                builtin_argument: Some(CLASS),
            },
        );
        self.list(&[V::Object(id)])
    }

    pub(super) fn construct_attribute_marker(&mut self, id: ObjectId, args: &[V]) -> R<V> {
        let values: Vec<_> = args.iter().map(|value| (None, value.share())).collect();
        let flags = self.attribute_flags(&values)?;
        self.heap
            .set_property(id, &bytes("flags")?, &V::Int(flags))
            .map_err(|_| "attribute flags")?;
        Ok(V::Object(id))
    }

    fn attribute_flags(&mut self, args: &[(Option<String>, V)]) -> R<i64> {
        let value = match args {
            [] => return Ok(ALL),
            [(name, value)] if name.as_deref().is_none_or(|name| name == "flags") => value,
            _ => return Err("invalid Attribute constructor arguments".into()),
        };
        let kind = match value {
            V::Int(flags) => return Ok(*flags),
            V::Bool(flags) => return Ok(i64::from(*flags)),
            V::Bytes(_) => {
                if let Ok(flags) = string(value)?.trim().parse::<i64>() {
                    return Ok(flags);
                }
                "string"
            }
            V::Null => "null",
            V::Array(_) => "array",
            other => other.kind(),
        };
        let message = format!(
            "Attribute::__construct(): Argument #1 ($flags) must be of type int, {kind} given"
        );
        self.thrown = Some(self.new_object("TypeError", vec![text(&message)?])?);
        Err(message)
    }

    fn instantiate_attribute(&mut self, attr: Reflected) -> R<V> {
        if attr.name.eq_ignore_ascii_case("Attribute") {
            let values = if let Some(flag) = attr.builtin_argument {
                vec![(None, V::Int(flag))]
            } else {
                self.attribute_values(&attr.arguments, &attr.scope)?
            };
            let flags = self.attribute_flags(&values)?;
            return self.new_object("Attribute", vec![V::Int(flags)]);
        }
        if attr.name.eq_ignore_ascii_case("Deprecated") {
            if attr.target & (FUNCTION | METHOD | CLASS_CONSTANT) == 0 {
                return self.raise_error(format!("Attribute \"Deprecated\" cannot target {} (allowed targets: function, method, class constant)", target_names(attr.target)));
            }
            if attr.repeated {
                return self.raise_error("Attribute \"Deprecated\" must not be repeated".into());
            }
            let values = self.attribute_values(&attr.arguments,&attr.scope)?;
            return self.deprecated_object(values,&attr.scope);
        }
        self.autoload(&attr.name)?;
        let Some(class) = self.classes.get(&attr.name.to_ascii_lowercase()) else {
            return self.raise_error(format!("Attribute class \"{}\" not found", attr.name));
        };
        let canonical = class.declared.clone();
        if class.is_abstract || class.kind != "class" {
            return self.raise_error(format!(
                "Cannot instantiate {} {canonical}",
                if class.is_abstract {
                    "abstract class"
                } else {
                    &class.kind
                }
            ));
        }
        let marker = class.attributes.clone();
        let Some(marker) = marker else {
            return self.raise_error(format!(
                "Attempting to use non-attribute class \"{canonical}\" as attribute"
            ));
        };
        let Some((_, flags)) = attributes(&marker.groups, &marker.scope)
            .find(|(name, _)| name.eq_ignore_ascii_case("Attribute"))
        else {
            return self.raise_error(format!(
                "Attempting to use non-attribute class \"{canonical}\" as attribute"
            ));
        };
        let flags = self.attribute_values(flags, &marker.scope)?;
        let flags = self.attribute_flags(&flags)?;
        if flags & !(ALL | REPEATABLE) != 0 {
            return self.raise_error("Invalid attribute flags specified".into());
        }
        if flags & attr.target == 0 {
            return self.raise_error(format!(
                "Attribute \"{canonical}\" cannot target {} (allowed targets: {})",
                target_names(attr.target),
                target_names(flags)
            ));
        }
        if attr.repeated && flags & REPEATABLE == 0 {
            return self.raise_error(format!("Attribute \"{canonical}\" must not be repeated"));
        }
        let constructor = self.method(&canonical, "__construct");
        if let Some(ctor) = constructor.as_ref().filter(|ctor| ctor.visibility != "public") {
            return self.raise_error(format!(
                "Call to {} {}::__construct() from global scope", ctor.visibility, ctor.ctx.class
            ));
        }
        let mut bound = Vec::new();
        for (name, value) in self.attribute_values(&attr.arguments, &attr.scope)? {
            let Some(name) = name else {
                bound.push(value);
                continue;
            };
            let parameter = constructor.as_ref().and_then(|ctor| {
                ctor.params.slots().iter().position(|slot| {
                    slot.name
                        .is_some_and(|i| ctor.params[i].s().strip_prefix('$') == Some(&name))
                })
            });
            let Some(index) = parameter else {
                return self.raise_error(format!("Unknown named parameter ${name}"));
            };
            if index >= bound.len() {
                bound.resize_with(index + 1, || V::Undefined);
            }
            if !matches!(bound[index], V::Undefined) {
                return self.raise_error(format!(
                    "Named parameter ${name} overwrites previous argument"
                ));
            }
            bound[index] = value;
        }
        let previous = self.call_trace.at_declaration(&attr.scope, attr.line);
        let result = self.new_object(&canonical, bound);
        self.call_trace.site = previous;
        result
    }
}

fn target_names(bits: i64) -> String {
    [
        (CLASS, "class"),
        (FUNCTION, "function"),
        (METHOD, "method"),
        (PROPERTY, "property"),
        (CLASS_CONSTANT, "class constant"),
        (PARAMETER, "parameter"),
    ]
    .into_iter()
    .filter_map(|(flag, name)| (bits & flag != 0).then_some(name))
    .collect::<Vec<_>>()
    .join(", ")
}

// Unit evaluation also accepts ordinary expressions. Reject runtime-only
// operations before evaluating a reflected declaration.
fn constant_expression(tokens: &Tokens) -> bool {
    for (index, token) in tokens.iter().enumerate() {
        let text = token.s();
        if text.starts_with('$')
            || matches!(
                text,
                "=" | "++"
                    | "--"
                    | "->"
                    | "?->"
                    | "..."
                    | "function"
                    | "fn"
                    | "yield"
                    | "throw"
                    | "include"
                    | "include_once"
                    | "require"
                    | "require_once"
                    | "eval"
            )
            || !constant_expression(token.body())
        {
            return false;
        }
        if text == "(" && index > 0 {
            let previous = tokens[index - 1].s();
            if previous == "[" || previous == "(" {
                return false;
            }
            let name = |value: &str| {
                value
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_alphabetic() || c == '_' || c == '\\')
            };
            if name(previous) && !previous.eq_ignore_ascii_case("array") {
                let mut first = index - 1;
                while first > 0 && (tokens[first].s() == "\\" || tokens[first - 1].s() == "\\") {
                    first -= 1;
                }
                if first == 0 || !tokens[first - 1].s().eq_ignore_ascii_case("new") {
                    return false;
                }
            }
        }
    }
    true
}
