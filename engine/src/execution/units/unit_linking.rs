//! Index unconditional entry-unit classes that can link without parent or
//! import resolution. A forward use resolves the original declaration once.
use super::*;

struct Declaration {
    context: Context,
    header: Code,
    body: T,
    modifiers: Code,
}

#[derive(Default)]
pub(super) struct Classes {
    pending: Map<String, Declaration>,
    linked: HashSet<(usize, u32)>,
    linked_functions: HashSet<(usize, u32)>,
}

impl Request {
    pub(super) fn index_functions(&mut self, context: &Context, tokens: &Tokens) -> R<()> {
        let mut context = context.clone();
        let mut index = 0;
        while index < tokens.len() {
            let mut prefix = index;
            while prefix > 0 && s(tokens, prefix - 1) == "[" {
                prefix -= 1;
            }
            let boundary = prefix == 0
                || matches!(s(tokens, prefix - 1), ";" | "{")
                || s(tokens, prefix - 1).starts_with('§');
            if !boundary {
                index += 1;
                continue;
            }
            let tail = &tokens[index..];
            let keyword = s(tail, 0);
            if matches!(keyword, "namespace" | "use") {
                let Some(end) = tail.iter().position(|token| matches!(token.s(), ";" | "{")) else {
                    break;
                };
                match keyword {
                    "namespace" if s(tail, end) == "{" => {
                        let mut lexical = context.clone();
                        lexical.in_namespace(spelling(&tail[1..end]));
                        self.index_functions(&lexical, tail[end].body())?;
                    }
                    "namespace" => context.in_namespace(spelling(&tail[1..end])),
                    _ => {
                        let statement = seek(tail, ";")?;
                        for (position, name) in context.import(&tail[1..statement])? {
                            self.ineffective_import(&context, position, &name)?;
                        }
                        index += statement + 1;
                        continue;
                    }
                }
                index += end + 1;
                continue;
            }
            if keyword == "declare" && s(tail, 1) == "(" {
                if let Some(rate) = super::ticks::directive(tail[1].body()) {
                    let rate = rate?;
                    if s(tail, 2) == ";" {
                        context.ticks = rate;
                        index += 3;
                        continue;
                    }
                    if s(tail, 2) == "{" {
                        let mut lexical = context.clone();
                        lexical.ticks = rate;
                        self.index_functions(&lexical, tail[2].body())?;
                        index += 3;
                        continue;
                    }
                }
            }
            if keyword.eq_ignore_ascii_case("function") {
                let lexical_name = s(tail, 1 + usize::from(s(tail, 1) == "&"));
                if control::label(lexical_name) {
                    let Some(end) = tail.iter().position(|token| matches!(token.s(), ";" | "{"))
                    else {
                        break;
                    };
                    if s(tail, end) == "{" {
                        let name = qualify(&context.ns, lexical_name).to_ascii_lowercase();
                        let frame = Frame {
                            ctx: context.clone(),
                            ..Default::default()
                        };
                        if let Some(previous) = self.functions.get(&name) {
                            let previous_file = previous.ctx.file.display();
                            let previous_line = previous.ctx.declaration_line.unwrap_or(1);
                            let line = tokens[index].source_line().unwrap_or(1);
                            return self.composition_error(&context,line,format!(
                                "Cannot redeclare function {}() (previously declared in {previous_file}:{previous_line})",
                                qualify(&context.ns,lexical_name)
                            ));
                        }
                        let fun = self.function(&frame, &tokens[prefix..=index + end], false)?;
                        self.functions.insert(name, fun);
                        if let Some(source) = context.source {
                            self.class_links
                                .linked_functions
                                .insert((source, tokens[index].pos));
                        }
                        index += end + 1;
                        continue;
                    }
                }
            }
            index += 1;
        }
        Ok(())
    }

    pub(super) fn is_linked_function(&self, context: &Context, token: &T) -> bool {
        context.source.is_some_and(|source| {
            self.class_links
                .linked_functions
                .contains(&(source, token.pos))
        })
    }

    pub(super) fn index_classes(&mut self, context: &Context, tokens: &Tokens) {
        // Imports and conditional class declarations retain their lexical
        // execution path. A forward index never guesses their scope.
        if tokens
            .iter()
            .any(|token| matches!(token.s(), "namespace" | "use"))
        {
            return;
        }
        let mut duplicates = HashSet::new();
        for (index, token) in tokens.iter().enumerate() {
            if !matches!(token.s(), "class" | "enum") {
                continue;
            }
            let mut start = index;
            while start > 0 && matches!(s(tokens, start - 1), "final" | "abstract" | "readonly" | "[") {
                start -= 1;
            }
            if start > 0 && !matches!(s(tokens, start - 1), ";" | "{") {
                continue;
            }
            let tail = &tokens[index..];
            let name = s(tail, 1);
            if !control::label(name) {
                continue;
            }
            let body = match token.s() {
                "class" if s(tail, 2) == "{" => 2,
                "enum" if s(tail, 2) == "{" => 2,
                "enum" if s(tail, 2) == ":" && s(tail, 4) == "{" => 4,
                _ => continue,
            };
            let class = qualify(&context.ns, name).to_ascii_lowercase();
            if duplicates.contains(&class) {
                continue;
            }
            if self.class_links.pending.remove(&class).is_some() {
                duplicates.insert(class);
                continue;
            }
            self.class_links.pending.insert(
                class,
                Declaration {
                    context: context.clone(),
                    header: Rc::from(&tail[..body]),
                    body: tail[body].clone(),
                    modifiers: Rc::from(&tokens[start..index]),
                },
            );
        }
    }

    pub(super) fn is_linked_class(&self, context: &Context, token: &T) -> bool {
        context
            .source
            .is_some_and(|source| self.class_links.linked.contains(&(source, token.pos)))
    }

    pub(super) fn link_pending_class(&mut self, name: &str) -> R<bool> {
        let Some(declaration) = self.class_links.pending.remove(&name.to_ascii_lowercase()) else {
            return Ok(false);
        };
        let frame = Frame {
            ctx: declaration.context,
            ..Default::default()
        };
        self.declare(&frame, &declaration.header, &declaration.body, &declaration.modifiers)?;
        if let Some(source) = frame.ctx.source {
            self.class_links
                .linked
                .insert((source, declaration.header[0].pos));
        }
        Ok(true)
    }
}
