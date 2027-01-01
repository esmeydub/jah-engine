//! Render assertion expressions with lexical grouping and executable bodies.
use super::*;

pub(super) fn expression_label(tokens: &Tokens, depth: usize) -> R<String> {
    label_at(tokens, depth, 0, false)
}

fn label_at(tokens: &Tokens, depth: usize, indent: usize, statements: bool) -> R<String> {
    if depth >= 32 {
        return Err("assertion expression depth limit".into());
    }
    let mut label = String::new();
    let mut previous = "";
    let mut new_class = false;
    let mut after_attribute = false;
    let mut after_nullable = false;
    let mut declaration = false;
    let mut statement_start = statements;
    let mut tokens = tokens.iter().peekable();
    while let Some(token) = tokens.next() {
        let word = token.s();
        if new_class && word != "(" && word != "{" && word != "\\" && previous != "new" && previous != "\\" {
            label.push_str("()");
            new_class = false;
        }
        if word == "new" {
            new_class = true;
        } else if matches!(word, "(" | "{") {
            new_class = false;
        }
        if statement_start {
            indent_line(&mut label, indent);
            statement_start = false;
        }
        let separates = |part: &str| {
            part.as_bytes()
                .first()
                .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, b'$' | b'_'))
        };
        let code_block = word == "{" && !matches!(previous, "->" | "?->" | "::" | "$");
        let nullable = word == "?" && matches!(previous, "" | ":" | "," | "public" | "protected" | "private" | ")");
        let space = previous == "," || previous == "=>" || word == "=>" || after_attribute
            || nullable && matches!(previous, "public" | "protected" | "private")
            || matches!(previous, "echo" | "print" | "return" | "throw") && word.starts_with(['\'', '"'])
            || matches!(previous, "new" | "function" | ":") && !matches!(word, "," | ";" | "[")
            || code_block
            || ((separates(previous) || previous == ")") && separates(word))
            || (!nullable && mano_amiga::rank(word) < 99 && !matches!(word, "!" | "~"))
            || (!after_nullable && mano_amiga::rank(previous) < 99 && !matches!(previous, "!" | "~"));
        after_nullable = nullable;
        after_attribute = token.is_attribute();
        declaration |= statements && (
            word == "class" && previous.is_empty()
                || word == "function" && matches!(previous, "" | "public" | "protected" | "private" | "static" | "final")
                    && tokens.peek().is_some_and(|next| separates(next.s()))
        );
        if space && !label.is_empty() && !label.ends_with([' ', '\n']) {
            label.push(' ');
        }
        if matches!(word.to_ascii_lowercase().as_str(), "exit" | "die")
            && !matches!(previous, "->" | "?->" | "::" | "\\" | "function" | "const")
        {
            label.push_str("\\exit(");
            if tokens.peek().is_some_and(|args| args.s() == "(") {
                let args = tokens.next().expect("peeked argument group");
                label.push_str(&label_at(args.body(), depth + 1, indent, false)?);
            }
            label.push(')');
            previous = ")";
            continue;
        }
        if after_attribute {
            label.push('#');
        }
        match word {
            "{" if code_block => {
                label.push_str("{\n");
                label.push_str(&label_at(token.body(), depth + 1, indent + 1, true)?);
                if !label.ends_with('\n') {
                    label.push('\n');
                }
                indent_line(&mut label, indent);
                label.push('}');
                if statements && tokens.peek().is_none_or(|next| !matches!(next.s(), ";" | "," | "(" | "[" | "->" | "?->" | "?" | ":" | "else" | "elseif")) {
                    label.push('\n');
                    if declaration {
                        label.push('\n');
                    }
                    statement_start = true;
                }
                declaration = false;
            }
            ";" if statements => {
                label.push_str(";\n");
                statement_start = true;
            }
            "(" | "[" | "{" => {
                label.push_str(word);
                label.push_str(&label_at(token.body(), depth + 1, indent, false)?);
                label.push(match word {
                    "(" => ')',
                    "[" => ']',
                    _ => '}',
                });
            }
            _ => {
                label.push_str(word);
                if word.starts_with(['\'', '"', '`']) {
                    label.push(char::from(word.as_bytes()[0]));
                }
            }
        }
        previous = if statement_start { "" } else if word == "(" { ")" } else if word == "{" { "}" } else if word == "[" { "]" } else { word };
        if label.len() > SOURCE_LIMIT {
            return Err("assertion expression size limit".into());
        }
    }
    if new_class && previous != "new" {
        label.push_str("()");
    }
    Ok(label)
}

fn indent_line(label: &mut String, indent: usize) {
    label.extend(std::iter::repeat_n(' ', 4 * indent));
}
