//! Unit declaration diagnostics and widening of integer defaults.
use super::super::diagnostics;
use super::{parts, s, Context, Request, Tokens, OUTPUT_LIMIT, R, T, V};
use crate::ini::Settings;
pub(super) fn float_only(head: &Tokens) -> bool {
    head.iter().any(|x| x.s().eq_ignore_ascii_case("float"))
        && !head.iter().any(|x| x.s().eq_ignore_ascii_case("int"))
}
pub(super) fn widen(value: V) -> V {
    match value {
        V::Int(n) => V::Float(n as f64),
        other => other,
    }
}
pub(super) fn default_value(head: &Tokens, value: V) -> V {
    if matches!(value, V::Int(_)) && float_only(head) {
        widen(value)
    } else {
        value
    }
}
fn param(p: &Tokens) -> Option<(usize, &str)> {
    p.iter()
        .enumerate()
        .find(|(_, t)| t.s().starts_with('$'))
        .map(|(i, t)| (i, t.s()))
}
fn implicit(p: &Tokens, i: usize) -> bool {
    if !s(p, i + 2).eq_ignore_ascii_case("null") || p.len() != i + 3 {
        return false;
    }
    let mut typed = false;
    for t in &p[..i] {
        match t.s() {
            "?" => return false,
            "[" | "public" | "protected" | "private" | "readonly" | "&" => {}
            word if word.eq_ignore_ascii_case("null") || word.eq_ignore_ascii_case("mixed") => {
                return false
            }
            _ => typed = true,
        }
    }
    typed
}
fn literal_default_kind(tokens: &Tokens) -> Option<&'static str> {
    let atom = match tokens {
        [item] => item,
        [sign, item] if matches!(sign.s(), "+" | "-")
            && item.s().as_bytes().first().is_some_and(u8::is_ascii_digit) => item,
        [name, group] if name.s().eq_ignore_ascii_case("array") && group.s() == "(" => return Some("array"),
        _ => return None,
    };
    let text = atom.s();
    if atom.binary().is_some() || text.starts_with(['\'', '"']) {
        return Some("string");
    }
    if text == "[" {
        return Some("array");
    }
    if text.eq_ignore_ascii_case("true") {
        return Some("true");
    }
    if text.eq_ignore_ascii_case("false") {
        return Some("false");
    }
    if text.as_bytes().first().is_some_and(|byte| byte.is_ascii_digit() || *byte == b'.') {
        let number = text.replace('_', "");
        if number.parse::<i64>().is_ok() {
            return Some("int");
        }
        if number.parse::<f64>().is_ok() {
            return Some("float");
        }
    }
    None
}

impl Request {
    pub(super) fn private_final_method_warning(&mut self, context: &Context, line: u32) -> R<()> {
        self.declaration_message(context, line, Settings::E_WARNING,
            "Private methods cannot be final as they are never overridden by other classes".into())
    }

    pub(super) fn declaration_message(&mut self, ctx: &Context, line: u32, level: i32, msg: String) -> R<()> {
        if self.settings.displays(level) {
            let prefix: &[u8] = if level == Settings::E_WARNING {
                b"\nWarning: "
            } else {
                b"\nDeprecated: "
            };
            diagnostics::render_at(
                &mut self.output,
                OUTPUT_LIMIT,
                ctx.file.as_os_str().as_encoded_bytes(),
                line,
                prefix,
                &[msg.as_bytes()],
            )
            .map_err(|_| "diagnostic limit")?;
        }
        Ok(())
    }
    pub(super) fn type_notice(&mut self, ctx: &Context, token: &T) -> R<()> {
        let Some(line) = token.source_line() else {
            return Ok(());
        };
        let what = match token.s() {
            "enum" => "an enum",
            "interface" => "an interface",
            "trait" => "a trait",
            "class" => "a class",
            _ => return Ok(()),
        };
        self.declaration_message(
            ctx,
            line,
            Settings::E_DEPRECATED,
            format!("Using \"_\" as {what} name is deprecated since 8.4"),
        )
    }
    pub(super) fn validate_literal_defaults(&mut self, context: &Context, parameters: &Tokens) -> R<()> {
        for argument in parts(parameters) {
            let Some((at, name)) = param(argument) else { continue; };
            if s(argument, at + 1) != "=" {
                continue;
            }
            let Some(kind) = literal_default_kind(&argument[at + 2..]) else { continue; };
            let mut annotation = &argument[..at];
            if annotation.last().is_some_and(|token| token.s() == "&") {
                annotation = &annotation[..annotation.len() - 1];
            }
            let Some(contract) = super::call_types::Contract::read(annotation, false) else { continue; };
            let accepted = contract.groups.iter().any(|group| {
                let [type_name] = group.as_slice() else { return false; };
                let lower = type_name.to_ascii_lowercase();
                lower == kind || lower == "mixed" || match (lower.as_str(), kind) {
                    ("bool", "true" | "false") | ("float", "int") | ("iterable", "array") => true,
                    _ => false,
                }
            });
            if !accepted {
                let expected = self.parameter_label(&contract, context);
                let found = if matches!(kind, "true" | "false") { "bool" } else { kind };
                return self.composition_error(context, context.declaration_line.unwrap_or(1),
                    format!("Cannot use {found} as default value for parameter {name} of type {expected}"));
            }
        }
        Ok(())
    }

    pub(super) fn signature_notices(
        &mut self,
        ctx: &Context,
        head: &Tokens,
        args: &Tokens,
        label: &str,
    ) -> R<()> {
        let magic = label.starts_with("__")
            && head
                .iter()
                .any(|t| matches!(t.s(), "private" | "protected"));
        if !magic && !args.iter().any(|t| t.s() == "=") {
            return Ok(());
        }
        let Some(line) = head.iter().find_map(|x| {
            if x.s() == "function" {
                x.source_line()
            } else {
                None
            }
        }) else {
            return Ok(());
        };
        if magic
            && matches!(
                label.to_ascii_lowercase().as_str(),
                "__get"
                    | "__set"
                    | "__unset"
                    | "__isset"
                    | "__call"
                    | "__callstatic"
                    | "__sleep"
                    | "__wakeup"
                    | "__serialize"
                    | "__unserialize"
                    | "__tostring"
                    | "__invoke"
                    | "__set_state"
                    | "__debuginfo"
            )
        {
            self.declaration_message(
                ctx,
                line,
                Settings::E_WARNING,
                format!(
                    "The magic method {}() must have public visibility",
                    ctx.method
                ),
            )?;
        }
        if !self.settings.displays(Settings::E_DEPRECATED) {
            return Ok(());
        }
        let required = parts(args)
            .enumerate()
            .filter_map(|(at, p)| {
                let (i, name) = param(p)?;
                (i + 1 == p.len() && !p.iter().any(|x| x.s() == "...")).then_some((at, name))
            })
            .last();
        for (at, p) in parts(args).enumerate() {
            let Some((i, name)) = param(p) else { continue };
            if s(p, i + 1) != "=" {
                continue;
            }
            let message = if implicit(p, i) {
                format!("{}(): Implicitly marking parameter {name} as nullable is deprecated, the explicit nullable type must be used instead",ctx.method)
            } else if let Some((_, last)) = required.filter(|(pos, _)| at < *pos) {
                format!("{}(): Optional parameter {name} declared before required parameter {last} is implicitly treated as a required parameter",ctx.method)
            } else {
                continue;
            };
            self.declaration_message(ctx, line, Settings::E_DEPRECATED, message)?;
        }
        Ok(())
    }
}

pub(super) fn record_field_type(class: &mut super::Class, scope: &Context, head: &Tokens, key: &str, has_default: bool) {
    if !has_default {
        class.no_field_default.insert(key.into());
    } else {
        class.no_field_default.remove(key);
    }
    let prefix: String = head.iter().map(T::s).take_while(|word| !word.starts_with('$'))
        .filter(|word| !matches!(*word, "[" | "public" | "protected" | "private" | "readonly" | "var" | "final" | "abstract"))
        .collect();
    if !prefix.is_empty() {
        class.field_types.insert(key.into(), prefix);
        let tokens = head.iter().position(|token| token.s().starts_with('$')).map_or(head, |index| &head[..index]);
        if let Some(contract) = super::call_types::Contract::read(tokens, false) {
            class.field_contracts.insert(key.into(), (contract, scope.clone()));
        }
    } else {
        class.field_types.remove(key);
        class.field_contracts.remove(key);
    }
}
