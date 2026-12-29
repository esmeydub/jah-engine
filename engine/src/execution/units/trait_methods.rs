//! Select trait methods after all class declarations are available. Aliases
//! still refer to their original trait when an insteadof rule excludes it.
use super::*;

pub(super) struct Source {
    owner: Option<String>,
    method: String,
}

pub(super) enum Adaptation {
    Precedence {
        source: Source,
        excluded: Vec<String>,
    },
    Alias {
        source: Source,
        name: Option<String>,
        visibility: Option<String>,
        final_position: Option<u32>,
    },
}

pub(super) fn adaptations(context: &Context, code: &Tokens) -> R<Vec<Adaptation>> {
    code.split(|token| token.s() == ";")
        .filter(|clause| !clause.is_empty())
        .map(|clause| {
            let position = clause
                .iter()
                .position(|token| matches!(token.s(), "insteadof" | "as"))
                .ok_or("trait adaptation operator")?;
            let source = &clause[..position];
            let source = if let Ok(separator) = seek(source, "::") {
                Source {
                    owner: Some(context.resolve(&spelling(&source[..separator]))),
                    method: at(source, separator + 1)?.s().to_ascii_lowercase(),
                }
            } else {
                Source {
                    owner: None,
                    method: at(source, 0)?.s().to_ascii_lowercase(),
                }
            };
            let tail = &clause[position + 1..];
            if s(clause, position) == "insteadof" {
                let excluded = parts(tail)
                    .map(|name| context.resolve(&spelling(name)))
                    .collect();
                return Ok(Adaptation::Precedence { source, excluded });
            }
            let visibility = property_access::read_visibility(tail).map(str::to_owned);
            let final_position = tail
                .iter()
                .find(|token| token.s() == "final")
                .map(|token| token.pos);
            let name = tail
                .iter()
                .rev()
                .map(T::s)
                .find(|word| !matches!(*word, "private" | "protected" | "public" | "final"))
                .map(str::to_owned);
            Ok(Adaptation::Alias {
                source,
                name,
                visibility,
                final_position,
            })
        })
        .collect()
}

struct Import {
    owner: String,
    name: String,
    function: Rc<Function>,
    abstract_method: bool,
    visibility: Option<String>,
    excluded: bool,
    final_position: Option<u32>,
}

impl Import {
    fn matches(&self, source: &Source) -> bool {
        self.name.eq_ignore_ascii_case(&source.method)
            && source
                .owner
                .as_ref()
                .is_none_or(|owner| self.owner.eq_ignore_ascii_case(owner))
    }

    fn label(&self) -> String {
        format!("{}::{}", self.owner, self.name)
    }
}

impl Request {
    pub(super) fn compose_trait_methods(
        &mut self,
        class: &mut Class,
        context: &Context,
        plan: &mut contracts::Composition,
        adaptations: &[Adaptation],
        declaration: &T,
    ) -> R<()> {
        let line = declaration.source_line().unwrap_or(1);
        let mut imports = Vec::new();
        for key in &plan.traits {
            let source = self.classes.get(key).ok_or("trait methods")?;
            for name in &source.method_order {
                let concrete = source.methods.get(name);
                if let Some(function) = concrete.or_else(|| source.signatures.get(name)) {
                    imports.push(Import {
                        owner: source.declared.clone(),
                        name: function.ctx.exposed_function_name().into(),
                        function: function.clone(),
                        abstract_method: concrete.is_none(),
                        visibility: None,
                        excluded: false,
                        final_position: None,
                    });
                }
            }
        }
        let mut aliases: Map<usize, Vec<Import>> = Map::new();
        for adaptation in adaptations {
            let source = match adaptation {
                Adaptation::Alias { source, .. } | Adaptation::Precedence { source, .. } => source,
            };
            let mut matching = imports
                .iter()
                .enumerate()
                .filter(|(_, item)| item.matches(source));
            let Some((index, item)) = matching.next() else {
                return self.composition_error(
                    context,
                    line,
                    format!(
                        "An alias was defined for method {}(), but this method does not exist",
                        source.method
                    ),
                );
            };
            if let Some((_, other)) = matching.next() {
                return self.composition_error(context, line, format!(
                    "An alias was defined for method {}(), which exists in both {} and {}. Use {}::{} or {}::{} to resolve the ambiguity",
                    item.name, item.owner, other.owner, item.owner, item.name, other.owner, other.name));
            }
            match adaptation {
                Adaptation::Precedence { excluded, .. } => {
                    for item in &mut imports {
                        if item.name.eq_ignore_ascii_case(&source.method)
                            && excluded
                                .iter()
                                .any(|owner| owner.eq_ignore_ascii_case(&item.owner))
                        {
                            item.excluded = true;
                        }
                    }
                }
                Adaptation::Alias {
                    name: Some(alias),
                    visibility,
                    final_position,
                    ..
                } => {
                    class.trait_aliases.push((alias.clone(), item.label()));
                    aliases.entry(index).or_default().push(Import {
                        owner: item.owner.clone(),
                        name: alias.clone(),
                        function: item.function.clone(),
                        abstract_method: item.abstract_method,
                        visibility: visibility.clone(),
                        excluded: false,
                        final_position: *final_position,
                    });
                }
                Adaptation::Alias {
                    name: None,
                    visibility,
                    final_position,
                    ..
                } => {
                    if visibility.is_some() {
                        imports[index].visibility.clone_from(visibility);
                    }
                    if final_position.is_some() {
                        imports[index].final_position = *final_position;
                    }
                }
            }
        }
        let mut selected: Map<String, String> = Map::new();
        let ordered = imports.into_iter().enumerate().flat_map(|(index, item)| {
            aliases
                .remove(&index)
                .unwrap_or_default()
                .into_iter()
                .chain(std::iter::once(item))
        });
        let mut obligations = Vec::new();
        for item in ordered {
            if item.excluded {
                continue;
            }
            if item.abstract_method {
                obligations.push(item);
                continue;
            }
            let key = item.name.to_ascii_lowercase();
            if let Some(first) = selected.get(&key) {
                if *first == item.label() {
                    continue;
                }
                let conflicting = item.function.ctx.function.as_str();
                return self.composition_error(context, line, format!(
                    "Trait method {}::{conflicting} has not been applied as {}::{}, because of collision with {first}",
                    item.owner, class.declared, item.name));
            }
            if class.methods.contains_key(&key) {
                continue;
            }
            selected.insert(key.clone(), item.label());
            plan.methods.push(key.clone());
            class.method_order.push(key.clone());
            let mut scope = item.function.ctx.clone();
            scope.class.clone_from(&context.class);
            scope.called.clone_from(&context.called);
            scope.alias_name = (item.name != scope.function).then(|| item.name.clone());
            let visibility = item
                .visibility
                .unwrap_or_else(|| item.function.visibility.clone());
            if let Some(position) = item.final_position {
                scope.final_function = true;
                if visibility == "private" && key != "__construct" {
                    let warning = self.call_trace.line_at(context, position).unwrap_or(line);
                    self.private_final_method_warning(context, warning)?;
                }
            }
            class.methods.insert(
                key,
                Rc::new(Function {
                    contract: item.function.contract.clone(),
                    ctx: scope,
                    attributes: item.function.attributes.clone(),
                    typed: item.function.typed,
                    result_contract: item.function.result_contract.clone(),
                    params: item.function.params.clone(),
                    body: item.function.body.clone(),
                    captures: Vars::new(),
                    visibility,
                }),
            );
        }
        self.check_trait_requirements(class, context, obligations, line)?;
        Ok(())
    }

    fn check_trait_requirements(
        &mut self,
        class: &mut Class,
        context: &Context,
        obligations: Vec<Import>,
        line: u32,
    ) -> R<()> {
        let mut missing = Vec::new();
        for item in obligations {
            let key = item.name.to_ascii_lowercase();
            let alias = item.name != item.function.ctx.function;
            if class.methods.contains_key(&key)
                || self
                    .method(&class.base, &key)
                    .is_some_and(|method| method.visibility != "private")
            {
                continue;
            }
            if !alias && item.function.visibility == "private" {
                continue;
            }
            if class.is_abstract || class.kind == "trait" {
                if class.signatures.contains_key(&key) {
                    continue;
                }
                class.method_order.push(key.clone());
                let mut scope = item.function.ctx.clone();
                scope.class.clone_from(&context.class);
                scope.called.clone_from(&context.called);
                scope.alias_name = alias.then_some(item.name);
                class.signatures.insert(
                    key,
                    Rc::new(Function {
                        contract: item.function.contract.clone(),
                        ctx: scope,
                        attributes: item.function.attributes.clone(),
                        typed: item.function.typed,
                        result_contract: item.function.result_contract.clone(),
                        params: item.function.params.clone(),
                        body: item.function.body.clone(),
                        captures: Vars::new(),
                        visibility: item
                            .visibility
                            .unwrap_or_else(|| item.function.visibility.clone()),
                    }),
                );
            } else if !missing.contains(&item.name) {
                missing.push(item.name);
            }
        }
        if missing.is_empty() {
            return Ok(());
        }
        let list = missing
            .iter()
            .take(3)
            .map(|name| format!("{}::{name}", class.declared))
            .collect::<Vec<_>>()
            .join(", ");
        let list = if missing.len() > 3 {
            format!("{list}, ...")
        } else {
            list
        };
        let method = if missing.len() == 1 {
            "method"
        } else {
            "methods"
        };
        self.composition_error(context, line, format!(
            "Class {} contains {} abstract {method} and must therefore be declared abstract or implement the remaining methods ({list})",
            class.declared, missing.len(),
        ))
    }
}
