//! Legacy Serializable contracts are checked at declaration time.
use super::*;

impl Request {
    pub(in crate::execution::units) fn check_legacy_serializable(
        &mut self,
        scope: &Context,
        decl: &Class,
        token: &T,
    ) -> R<()> {
        let member = decl
            .interfaces
            .iter()
            .any(|name| self.is_a(name, "Serializable"))
            || (!decl.base.is_empty() && self.is_a(&decl.base, "Serializable"));
        if !member || decl.kind == "interface" || decl.is_abstract {
            return Ok(());
        }
        let line = token.source_line().unwrap_or(1);
        if decl.kind == "enum" {
            self.report_serializable_deprecation(scope, decl, line)?;
            return self.composition_error(
                scope,
                line,
                format!(
                    "Enum {} cannot implement the Serializable interface",
                    decl.declared
                ),
            );
        }
        let method = |name: &str| {
            decl.methods
                .get(name)
                .cloned()
                .or_else(|| self.method(&decl.base, name))
        };
        let missing: Vec<_> = ["serialize", "unserialize"]
            .into_iter()
            .filter(|name| method(name).is_none())
            .collect();
        if !missing.is_empty() {
            let count = missing.len();
            let list = missing
                .iter()
                .map(|name| format!("Serializable::{name}"))
                .collect::<Vec<_>>()
                .join(", ");
            return self.composition_error(scope, line, format!(
                "Class {} contains {count} abstract method{} and must therefore be declared abstract or implement the remaining methods ({list})",
                decl.declared, if count == 1 { "" } else { "s" },
            ));
        }
        if method("__serialize").is_none() || method("__unserialize").is_none() {
            self.report_serializable_deprecation(scope, decl, line)?;
        }
        Ok(())
    }

    fn report_serializable_deprecation(
        &mut self,
        scope: &Context,
        decl: &Class,
        line: u32,
    ) -> R<()> {
        let frame = Frame {
            ctx: scope.clone(),
            ..Frame::default()
        };
        self.unit_deprecation_at(&frame, Some(line), &format!(
            "{} implements the Serializable interface, which is deprecated. Implement __serialize() and __unserialize() instead (or in addition, if support for old PHP versions is necessary)",
            decl.declared,
        ))
    }
}
