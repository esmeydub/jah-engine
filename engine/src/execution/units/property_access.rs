//! PHP read and write visibility are independent. Keep the contracts with
//! the declaration so inheritance, references and writes consult one owner.
use super::*;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Setter {
    Public,
    Protected,
    Private,
}

impl Setter {
    fn label(self) -> &'static str {
        match self {
            Self::Public => "public(set)",
            Self::Protected => "protected(set)",
            Self::Private => "private(set)",
        }
    }
    pub(super) fn modifier(self) -> i64 {
        match self {
            Self::Public => 0,
            Self::Protected => 2048,
            Self::Private => 4096,
        }
    }
}

pub(super) fn explicit_setter(tokens: &Tokens) -> Option<Setter> {
    tokens.windows(2).find_map(|pair| {
        if s(pair, 1) != "(" || s(pair[1].body(), 0) != "set" {
            return None;
        }
        match s(pair, 0) {
            "public" => Some(Setter::Public),
            "protected" => Some(Setter::Protected),
            "private" => Some(Setter::Private),
            _ => None,
        }
    })
}

pub(super) fn read_visibility(tokens: &Tokens) -> Option<&str> {
    tokens.iter().enumerate().find_map(|(i, t)| {
        let name = t.s();
        if !matches!(name, "public" | "private" | "protected") {
            return None;
        }
        if s(tokens, i + 1) == "(" && s(tokens[i + 1].body(), 0) == "set" {
            return None;
        }
        Some(name)
    })
}

pub(super) fn allows_dynamic(prefix: &Tokens, scope: &Context) -> bool {
    prefix.iter().filter(|token| token.s() == "[").any(|group| {
        parts(group.body()).any(|attribute| {
            let end = seek(attribute, "(").unwrap_or(attribute.len());
            scope
                .resolve(&spelling(&attribute[..end]))
                .eq_ignore_ascii_case("AllowDynamicProperties")
        })
    })
}

impl Request {
    fn can_set(&self, setter: Setter, owner: &str, scope: &str) -> bool {
        match setter {
            Setter::Public => true,
            Setter::Private => owner.eq_ignore_ascii_case(scope),
            Setter::Protected => {
                owner.eq_ignore_ascii_case(scope)
                    || !scope.is_empty() && (self.is_a(scope, owner) || self.is_a(owner, scope))
            }
        }
    }

    pub(super) fn setter_owner<'a>(&'a self, owner: &'a Class, name: &str, setter: Setter) -> &'a str {
        if !matches!(setter, Setter::Protected) {
            return &owner.declared;
        }
        let mut prototype = owner;
        let mut parent = &owner.base;
        while let Some(candidate) = self.classes.get(&parent.to_ascii_lowercase()) {
            if candidate
                .property_order
                .iter()
                .any(|property| property == name)
            {
                if candidate
                    .visibility
                    .get(name)
                    .is_some_and(|visibility| visibility == "private")
                {
                    break;
                }
                prototype = candidate;
            }
            parent = &candidate.base;
        }
        &prototype.declared
    }

    fn visibility_error(
        &self,
        name: &str,
        owner: &Class,
        scope: &str,
        setter: Setter,
        op: &str,
    ) -> String {
        let modifier = setter.label();
        let readonly =
            if owner.hook_contract.readonly.contains(name) && !matches!(setter, Setter::Private) {
                " readonly"
            } else {
                ""
            };
        let scope = if scope.is_empty() {
            "global scope".into()
        } else {
            format!("scope {scope}")
        };
        format!(
            "Cannot {op} {modifier}{readonly} property {}::${name} from {scope}",
            owner.declared
        )
    }

    pub(super) fn check_field_write(
        &mut self,
        frame: &Frame,
        class: &str,
        object: ObjectId,
        name: &str,
        removing: bool,
    ) -> R<()> {
        let value = self
            .heap
            .property(object, name.as_bytes())
            .map_err(|_| "property write access")?;
        let Some(owner) = self.reflected_property_owner(class, name) else {
            if !removing && object_map_contracts::rejects_dynamic_properties(class) {
                return self.raise_error(format!("Cannot create dynamic property {class}::${name}"));
            }
            if !removing && value.is_none() && !self.is_a(class, "stdClass") {
                let mut ancestor = class;
                let mut ordinary = false;
                while let Some(decl) = self.classes.get(&ancestor.to_ascii_lowercase()) {
                    ordinary = true;
                    if decl.readonly_class {
                        return self.raise_error(format!(
                            "Cannot create dynamic property {class}::${name}"
                        ));
                    }
                    if decl.allow_dynamic {
                        return Ok(());
                    }
                    ancestor = &decl.base;
                }
                if ordinary && self.method(class, "__set").is_none() {
                    return self.unit_deprecation(
                        frame,
                        &format!("Creation of dynamic property {class}::${name} is deprecated"),
                    );
                }
            }
            return Ok(());
        };
        let op = if removing { "unset" } else { "modify" };
        let readonly = owner.hook_contract.readonly.contains(name);
        if readonly && value.is_some_and(|value| !matches!(value, V::Undefined))
            && !self.clone_writes.get(&object).is_some_and(|written| !written.contains(name))
        {
            return self.raise_error(format!(
                "Cannot {op} readonly property {}::${name}",
                owner.declared
            ));
        }
        let mode = owner
            .set_visibility
            .get(name)
            .copied()
            .or(readonly.then_some(Setter::Protected));
        if let Some(setter) = mode {
            if !self.can_set(
                setter,
                self.setter_owner(owner, name, setter),
                &frame.ctx.class,
            ) {
                let magic = if removing { "__unset" } else { "__set" };
                if value.is_none() && self.method(class, magic).is_some() {
                    return Ok(());
                }
                return self.raise_error(self.visibility_error(
                    name,
                    owner,
                    &frame.ctx.class,
                    setter,
                    op,
                ));
            }
        }
        Ok(())
    }

    pub(super) fn check_readonly_indirection(&mut self, object: ObjectId, field: &str) -> R<()> {
        let class = self.object_class(&V::Object(object))?;
        if let Some(owner) = self.reflected_property_owner(&class, field)
            .filter(|owner| owner.hook_contract.readonly.contains(field))
        {
            return self.raise_error(format!("Cannot indirectly modify readonly property {}::${field}",owner.declared));
        }
        Ok(())
    }

    pub(super) fn check_field_reference(
        &mut self,
        frame: &Frame,
        class: &str,
        object: ObjectId,
        name: &str,
    ) -> R<Option<V>> {
        let Some(owner) = self.reflected_property_owner(class, name) else {
            return Ok(None);
        };
        if owner.hook_contract.readonly.contains(name) {
            return self.raise_error(format!(
                "Cannot indirectly modify readonly property {}::${name}",
                owner.declared
            ));
        }
        if let Some(&setter) = owner.set_visibility.get(name) {
            if !self.can_set(
                setter,
                self.setter_owner(owner, name, setter),
                &frame.ctx.class,
            ) {
                let value = self
                    .heap
                    .property(object, name.as_bytes())
                    .map_err(|_| "property reference access")?;
                if let Some(value @ V::Object(_)) = value {
                    let value = value.share();
                    let reference = self
                        .heap
                        .reference_for(&value)
                        .map_err(|_| "readonly object copy")?;
                    return Ok(Some(V::Reference(reference)));
                }
                return self.raise_error(self.visibility_error(
                    name,
                    owner,
                    &frame.ctx.class,
                    setter,
                    "indirectly modify",
                ));
            }
        }
        Ok(None)
    }
}
