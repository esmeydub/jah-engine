//! Validate initializer restrictions before the request executes any unit statement.
use super::*;

fn find_new(tokens: &Tokens) -> Option<&T> {
    for (index, token) in tokens.iter().enumerate() {
        if token.s().eq_ignore_ascii_case("new")
            && !matches!(s(tokens, index.wrapping_sub(1)), "::" | "->" | "?->")
        {
            return Some(token);
        }
        if let Some(nested) = find_new(token.body()) {
            return Some(nested);
        }
    }
    None
}

fn class_member_initializers(mut members: &Tokens) -> Option<&T> {
    while !members.is_empty() {
        let end = members.iter().position(|token| matches!(token.s(), ";" | "{"))?;
        let head = &members[..end];
        if let Ok(assignment) = seek(head, "=") {
            let declaration = &head[..assignment];
            if !declaration.iter().any(|token| token.s() == "function")
                && declaration.iter().any(|token| token.s() == "const" || token.s().starts_with('$'))
            {
                if let Some(token) = find_new(&head[assignment + 1..]) {
                    return Some(token);
                }
            }
        }
        members = &members[end + 1..];
    }
    None
}

fn invalid_class_initializer(tokens: &Tokens) -> Option<&T> {
    for (index, token) in tokens.iter().enumerate() {
        if matches!(token.s(), "class" | "trait" | "interface" | "enum")
            && !matches!(s(tokens, index.wrapping_sub(1)), "::" | "->" | "?->" | "function")
        {
            let body = tokens[index + 1..].iter().find(|item| matches!(item.s(), ";" | "{"));
            if let Some(body) = body.filter(|item| item.s() == "{") {
                if let Some(invalid) = class_member_initializers(body.body()) {
                    return Some(invalid);
                }
            }
        }
        if let Some(invalid) = invalid_class_initializer(token.body()) {
            return Some(invalid);
        }
    }
    None
}

fn temporary_unset(tokens: &Tokens) -> Option<&T> {
    for (index, token) in tokens.iter().enumerate() {
        if token.s().eq_ignore_ascii_case("unset") && s(tokens, index + 1) == "(" {
            for operand in parts(tokens[index + 1].body()) {
                let operand = if let [group] = operand {
                    if group.s() == "(" { group.body() } else { operand }
                } else {
                    operand
                };
                if let Ok(scope) = seek(operand, "::") {
                    let constant = s(operand, scope + 1);
                    if !constant.starts_with('$')
                        && matches!(s(operand, scope + 2), "->" | "[")
                    {
                        return operand.get(scope);
                    }
                }
            }
        }
        if let Some(found) = temporary_unset(token.body()) {
            return Some(found);
        }
    }
    None
}

impl Request {
    pub(super) fn validate_unit_initializers(&mut self, context: &Context, tokens: &Tokens) -> R<()> {
        if let Some(token) = invalid_class_initializer(tokens) {
            let line = self.call_trace.line_at(context, token.pos).or_else(|| token.source_line()).unwrap_or(1);
            return self.composition_error(context, line,
                "New expressions are not supported in this context".into());
        }
        if let Some(token) = temporary_unset(tokens) {
            let line = self.call_trace.line_at(context, token.pos).or_else(|| token.source_line()).unwrap_or(1);
            return self.composition_error(context, line,
                "Cannot use temporary expression in write context".into());
        }
        Ok(())
    }
}
