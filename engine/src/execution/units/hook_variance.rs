//! Compare the domains of inherited property accessors. A getter may narrow
//! its result and a setter must continue to accept its prototype's inputs.
use super::*;

impl Request {
    fn hook_atom_subtype(&self, child: &str, base: &str, declaring: &Class) -> bool {
        if child.eq_ignore_ascii_case(base) || base.eq_ignore_ascii_case("mixed") || child == "never" {
            return true;
        }
        if matches!((child, base), ("true" | "false", "bool") | ("array", "iterable")) {
            return true;
        }
        if base == "iterable" {
            return self.is_a(child, "Traversable");
        }
        if base == "object" {
            return !Self::primitive_hook_type(child);
        }
        if Self::primitive_hook_type(child) || Self::primitive_hook_type(base) {
            return false;
        }
        self.is_a(child, base) || child.eq_ignore_ascii_case(&declaring.declared)
            && std::iter::once(&declaring.base).chain(&declaring.interfaces)
                .any(|parent| !parent.is_empty() && self.is_a(parent, base))
    }

    fn primitive_hook_type(name: &str) -> bool {
        matches!(name, "int" | "float" | "string" | "bool" | "true" | "false"
            | "array" | "iterable" | "object" | "callable" | "null" | "mixed" | "never" | "void")
    }

    fn hook_type_contains(
        &self, outer: Option<(&call_types::Contract, &Context)>,
        inner: Option<(&call_types::Contract, &Context)>, declaring: &Class,
    ) -> bool {
        let Some((outer, outer_scope)) = outer else { return true };
        let Some((inner, inner_scope)) = inner else {
            return outer.groups.iter().any(|group| matches!(group.as_slice(), [atom] if atom == "mixed"));
        };
        let resolve = |atom: &str, scope: &Context| {
            let lowercase = atom.to_ascii_lowercase();
            if Self::primitive_hook_type(&lowercase) { return lowercase; }
            if lowercase == "parent" && scope.class.eq_ignore_ascii_case(&declaring.declared) {
                return declaring.base.clone();
            }
            self.scoped_type(scope, atom)
        };
        for subset in &inner.groups {
            // Iterable is a language alias for Traversable|array in a union.
            let variants = if matches!(subset.as_slice(), [atom] if atom.eq_ignore_ascii_case("iterable")) {
                vec![vec!["array".to_owned()], vec!["Traversable".to_owned()]]
            } else {
                vec![subset.iter().map(|atom| resolve(atom, inner_scope)).collect()]
            };
            for narrower in variants {
                if !outer.groups.iter().any(|superset| superset.iter().all(|base| {
                    let base = resolve(base, outer_scope);
                    narrower.iter().any(|child| self.hook_atom_subtype(child, &base, declaring))
                })) {
                    return false;
                }
            }
        }
        true
    }

    pub(super) fn accessor_variance_error(
        &self, child: &Class, base: &Class, property: &str,
        setter: bool, accessor: &Accessor, prototype: &Accessor,
    ) -> Option<String> {
        let child_type = if setter {
            accessor.parameter_contract.as_ref().map(|ty| (ty, &accessor.ctx))
        } else {
            child.field_contracts.get(property).map(|(ty, scope)| (ty, scope))
        };
        let parent_default = base.field_contracts.get(property);
        let parent_type = if setter {
            prototype.parameter_contract.as_ref().map(|ty| (ty, &prototype.ctx))
        } else {
            parent_default.map(|(ty, scope)| (ty, scope))
        };
        let compatible = if setter {
            self.hook_type_contains(child_type, parent_type, child)
        } else {
            self.hook_type_contains(parent_type, child_type, child)
        };
        if compatible { return None }
        let render = |owner: &Class, method: &Accessor, ty: Option<(&call_types::Contract, &Context)>| {
            let rendered = ty.map(|(ty, scope)| super::reflection_types::ReflectedType::for_contract(ty, scope).render());
            if setter {
                let prefix = rendered.map_or_else(String::new, |ty| format!("{ty} "));
                format!("{}::${property}::set({prefix}{}): void", owner.declared, method.parameter)
            } else {
                let suffix = rendered.map_or_else(String::new, |ty| format!(": {ty}"));
                format!("{}::${property}::get(){suffix}", owner.declared)
            }
        };
        Some(format!(
            "Declaration of {} must be compatible with {}",
            render(child, accessor, child_type), render(base, prototype, parent_type),
        ))
    }
}
