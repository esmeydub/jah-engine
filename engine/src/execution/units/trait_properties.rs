//! Merge trait properties after the class's own declarations. A compatible
//! local declaration keeps its metadata and property order.
use super::*;

impl Request {
    pub(super) fn compose_trait_properties(
        &mut self, class: &mut Class, context: &Context, traits: &[String], declaration: &T,
    ) -> R<()> {
        let mut origins: Map<String, String> = Map::new();
        for trait_key in traits {
            let origin = self.classes.get(trait_key).ok_or("trait properties")?;
            for name in &origin.property_order {
                let previous = if class.property_order.contains(name) {
                    Some((
                        &*class,
                        origins.get(name).map_or(class.declared.as_str(), String::as_str),
                    ))
                } else {
                    self.inherited_trait_property(&class.base, name)
                        .map(|owner| (owner, owner.declared.as_str()))
                };
                if let Some((previous, owner)) = previous {
                    let hooked = [false, true].into_iter().any(|write| {
                        let key = (name.clone(), write);
                        previous.hooks.contains_key(&key) || origin.hooks.contains_key(&key)
                    });
                    let explanation = if hooked {
                        Some(("hooked property", "Conflict resolution between hooked properties is currently not supported."))
                    } else if !compatible(previous, origin, name, &class.declared, &class.base)? {
                        Some(("property", "However, the definition differs and is considered incompatible."))
                    } else {
                        None
                    };
                    if let Some((kind, explanation)) = explanation {
                        let message = format!(
                            "{owner} and {} define the same {kind} (${name}) in the composition of {}. {explanation} Class was composed",
                            origin.declared, class.declared,
                        );
                        let line = declaration.source_line().unwrap_or(1);
                        return self.composition_error(context, line, message);
                    }
                    if class.property_order.contains(name) {
                        continue;
                    }
                }
                origins.insert(name.clone(), origin.declared.clone());
                import_property(class, origin, context, name);
            }
            class.hook_contract.import_trait(&origin.hook_contract, &context.class);
        }
        Ok(())
    }

    fn inherited_trait_property<'a>(&'a self, mut parent: &'a str, name: &str) -> Option<&'a Class> {
        while let Some(candidate) = self.classes.get(&parent.to_ascii_lowercase()) {
            if candidate.property_order.iter().any(|entry| entry == name) {
                if candidate.visibility.get(name).is_none_or(|visibility| visibility != "private") {
                    return Some(candidate);
                }
                break;
            }
            parent = &candidate.base;
        }
        None
    }
}

fn compatible(left: &Class, right: &Class, name: &str, target: &str, base: &str) -> R<bool> {
    if left.visibility.get(name) != right.visibility.get(name)
        || left.set_visibility.get(name) != right.set_visibility.get(name)
        || left.hook_contract.readonly.contains(name) != right.hook_contract.readonly.contains(name)
        || left.statics.contains_key(name) != right.statics.contains_key(name)
        || left.no_field_default.contains(name) != right.no_field_default.contains(name)
        || property_type(left, name, &left.declared, &left.base) != property_type(right, name, target, base)
    {
        return Ok(false);
    }
    if left.field_defaults.contains_key(name) || right.field_defaults.contains_key(name) {
        return Ok(true);
    }
    let initial = |class: &Class| class.statics.get(name).or_else(|| class.fields.get(name)).map(V::share);
    match (initial(left), initial(right)) {
        (None, None) | (Some(V::Undefined), Some(V::Undefined)) => Ok(true),
        (Some(a), Some(b)) => yes(&expr::binary("===", &a, &b)?),
        _ => Ok(false),
    }
}

fn property_type(owner: &Class, name: &str, class: &str, base: &str) -> Option<Vec<Vec<String>>> {
    if let Some(contract) = owner.static_contracts.get(name) {
        return Some(contract.normalized_type(class, base));
    }
    owner.field_contracts.get(name).map(|(contract, scope)| {
        contract.normalized_type(scope, class, base)
    })
}

fn import_property(target: &mut Class, source: &Class, context: &Context, name: &str) {
    target.property_order.push(name.into());
    if let Some(value) = source.fields.get(name) {
        target.field_order.push(name.into());
        target.fields.insert(name.into(), value.share());
    }
    if let Some(value) = source.static_defaults.get(name).or_else(|| source.statics.get(name)) {
        target.static_order.push(name.into());
        target.statics.insert(name.into(), value.share());
    }
    if let Some(contract) = source.static_contracts.get(name) {
        target.static_contracts.insert(name.into(), contract.rebind(&context.class));
    }
    if let Some(visibility) = source.visibility.get(name) {
        target.visibility.insert(name.into(), visibility.clone());
    }
    if let Some(setter) = source.set_visibility.get(name) {
        target.set_visibility.insert(name.into(), *setter);
    }
    if let Some(attributes) = source.property_attributes.get(name) {
        target.property_attributes.insert(name.into(), attributes.clone());
    }
    if let Some(ty) = source.field_types.get(name) {
        target.field_types.insert(name.into(), ty.clone());
    }
    if let Some((contract, scope)) = source.field_contracts.get(name) {
        let mut scope = scope.clone();
        scope.class.clone_from(&context.class);
        scope.called.clone_from(&context.called);
        target.field_contracts.insert(name.into(), (contract.clone(), scope));
    }
    if let Some(value) = source.field_defaults.get(name) {
        target.field_defaults.insert(name.into(), value.rebind(context));
    }
    if source.no_field_default.contains(name) {
        target.no_field_default.insert(name.into());
    }
    for write in [false, true] {
        let key = (name.into(), write);
        if let Some(accessor) = source.hooks.get(&key) {
            let mut scope = accessor.ctx.clone();
            scope.class.clone_from(&context.class);
            scope.called.clone_from(&context.called);
            target.hooks.insert(key, Rc::new(Accessor {
                ctx: scope,
                attributes: accessor.attributes.clone(),
                body: accessor.body.clone(),
                parameter: accessor.parameter.clone(),
                parameter_contract: accessor.parameter_contract.clone(),
                sensitive_parameter: accessor.sensitive_parameter,
                result_contract: accessor.result_contract.clone(),
                short: accessor.short,
            }));
        }
    }
}
