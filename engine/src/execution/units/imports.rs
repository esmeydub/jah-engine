//! Imports are lexical metadata shared by preparation and execution.
use super::*;

#[derive(Clone, Copy)]
enum Kind {
    Class,
    Function,
    Constant,
}

fn kind(tokens: &Tokens, fallback: Kind) -> (Kind, &Tokens) {
    match s(tokens, 0) {
        "function" => (Kind::Function, &tokens[1..]),
        "const" => (Kind::Constant, &tokens[1..]),
        _ => (fallback, tokens),
    }
}

impl Context {
    pub(super) fn in_namespace(&mut self, namespace: String) {
        self.ns = namespace;
        self.aliases = Imports::default();
        self.imported_functions = Imports::default();
        self.imported_constants = Imports::default();
    }

    pub(super) fn import(&mut self, tokens: &Tokens) -> R<()> {
        let (default, body) = kind(tokens, Kind::Class);
        for item in parts(body) {
            if let Some(group) = item.last().filter(|token| token.s() == "{") {
                let prefix = spelling(&item[..item.len() - 1]);
                let prefix = prefix.trim_matches('\\');
                for entry in parts(group.body()) {
                    let (usage, name) = kind(entry, default);
                    self.import_one(usage, prefix, name)?;
                }
            } else {
                let (usage, name) = kind(item, default);
                self.import_one(usage, "", name)?;
            }
        }
        Ok(())
    }

    fn import_one(&mut self, kind: Kind, prefix: &str, tokens: &Tokens) -> R<()> {
        let split = seek(tokens, "as").unwrap_or(tokens.len());
        let source = spelling(&tokens[..split]);
        let target = qualify(prefix, &source);
        let name = if split < tokens.len() {
            s(tokens, split + 1)
        } else {
            target.rsplit('\\').next().ok_or("import alias")?
        };
        if name.is_empty() {
            return Err("missing import alias".into());
        }
        let map = match kind {
            Kind::Class => &mut self.aliases,
            Kind::Function => &mut self.imported_functions,
            Kind::Constant => &mut self.imported_constants,
        };
        map.insert(name.to_ascii_lowercase(), target);
        Ok(())
    }
}
