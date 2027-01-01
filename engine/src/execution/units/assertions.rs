//! Direct assertions may skip evaluating their operands. Indirect calls use the
//! same failure handling after ordinary argument evaluation.
use super::*;

impl Request {
    pub(super) fn assert_expression(&mut self, frame: &mut Frame, tokens: &Tokens) -> R<V> {
        if self.settings.assertions <= 0 {
            return Ok(V::Bool(true));
        }
        let mut arguments = parts(tokens);
        let first = arguments.next();
        let only = first.filter(|_| arguments.next().is_none());
        let args = self.bind_arguments(frame, tokens, None, true)?;
        if only.is_some() && args.values.is_empty() && args.named.len() == 1
            && args.named[0].0 == "description"
        {
            return self.raise_error("Named parameter $description overwrites previous argument".into());
        }
        self.assert_named(frame, args, only)
    }

    pub(super) fn assert_named(
        &mut self, frame: &Frame, args: call_arguments::Arguments, expression: Option<&Tokens>,
    ) -> R<V> {
        let mut values = if args.named.is_empty() { args.values } else { self.bind_assert_arguments(args)? };
        if let Some(expression) = expression {
            if values.len() == 1 && !yes(&values[0])? {
                let label = if s(expression, 1) == ":" {
                    format!("{}: {}", s(expression, 0), expression_label(&expression[2..], 0)?)
                } else {
                    expression_label(expression, 0)?
                };
                values.push(text(&format!("assert({label})"))?);
            }
        }
        self.assert_result(frame, values)
    }

    pub(super) fn assert_result(&mut self, frame: &Frame, args: Vec<V>) -> R<V> {
        if !(1..=2).contains(&args.len()) {
            return self.native_exception(
                "ArgumentCountError",
                format!(
                    "assert() expects {} arguments, {} given",
                    if args.is_empty() {
                        "at least 1"
                    } else {
                        "at most 2"
                    },
                    args.len()
                ),
            );
        }
        if self.settings.assertions <= 0 || yes(&args[0])? {
            return Ok(V::Bool(true));
        }
        if let Some(value @ V::Object(_)) = args.get(1) {
            if self.is_a(&self.object_class(value)?, "Throwable") {
                self.thrown = Some(value.share());
                return Err("assertion threw an exception".into());
            }
        }
        let description =
            match args.get(1) {
                Some(V::Object(_)) => return self.native_exception(
                    "TypeError",
                    "assert(): Argument #2 ($description) must be of type Throwable|string|null"
                        .into(),
                ),
                Some(value) => string(value)?,
                None => String::new(),
            };
        if !self.settings.assertion_exceptions {
            self.unit_warning(frame, None, &format!("assert(): {description} failed"))?;
            return Ok(V::Bool(false));
        }
        let mut context = Context::default();
        context.function = "assert".into();
        self.call_trace.enter(&context, None, args.into())?;
        let result = self.native_exception("AssertionError", description);
        self.call_trace.leave();
        result
    }
}

fn expression_label(tokens: &Tokens, depth: usize) -> R<String> {
    if depth >= 32 {
        return Err("assertion expression depth limit".into());
    }
    let mut label = String::new();
    let mut previous = "";
    let mut new_class = false;
    let mut tokens = tokens.iter().peekable();
    while let Some(token) = tokens.next() {
        let word = token.s();
        if new_class && word != "(" && word != "\\" && previous != "new" && previous != "\\" {
            label.push_str("()");
            new_class = false;
        }
        if word == "new" {
            new_class = true;
        } else if word == "(" {
            new_class = false;
        }
        let separates = |part: &str| {
            part.as_bytes()
                .first()
                .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, b'$' | b'_'))
        };
        if previous == ","
            || previous == "new"
            || ((separates(previous) || previous == ")") && separates(word))
            || (mano_amiga::rank(word) < 99 && !matches!(word, "!" | "~"))
            || (mano_amiga::rank(previous) < 99 && !matches!(previous, "!" | "~"))
        {
            if !label.is_empty() && !label.ends_with(' ') {
                label.push(' ');
            }
        }
        if matches!(word.to_ascii_lowercase().as_str(), "exit" | "die")
            && !matches!(previous, "->" | "?->" | "::" | "\\" | "function" | "const")
        {
            label.push_str("\\exit(");
            if tokens.peek().is_some_and(|args| args.s() == "(") {
                let args = tokens.next().expect("peeked argument group");
                label.push_str(&expression_label(args.body(), depth + 1)?);
            }
            label.push(')');
            previous = ")";
            continue;
        }
        match word {
            "(" | "[" | "{" => {
                label.push_str(word);
                label.push_str(&expression_label(token.body(), depth + 1)?);
                label.push(match word {
                    "(" => ')',
                    "[" => ']',
                    _ => '}',
                });
            }
            _ => label.push_str(word),
        }
        previous = if word == "(" { ")" } else { word };
        if label.len() > SOURCE_LIMIT {
            return Err("assertion expression size limit".into());
        }
    }
    if new_class && previous != "new" {
        label.push_str("()");
    }
    Ok(label)
}
