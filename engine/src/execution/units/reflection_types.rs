//! PHP reflection projects immutable callable contracts into native type objects.
use super::*;

#[derive(Clone)]
pub(super) enum ReflectedType {
    Named {
        name: String,
        builtin: bool,
        nullable: bool,
    },
    Intersection(Vec<Self>),
    Union(Vec<Self>),
}

const BUILTIN_ORDER: [&str; 15] = [
    "static", "callable", "object", "array", "string", "int", "float", "bool", "false", "true",
    "null", "iterable", "mixed", "never", "void",
];

impl ReflectedType {
    fn named(name: impl Into<String>, builtin: bool, nullable: bool) -> Self {
        Self::Named {
            name: name.into(),
            builtin,
            nullable,
        }
    }

    fn declared_name(name: &str, scope: &Context) -> Self {
        let lower = name.to_ascii_lowercase();
        if BUILTIN_ORDER.contains(&lower.as_str()) {
            let builtin = lower != "static";
            let nullable = matches!(lower.as_str(), "null" | "mixed");
            Self::named(lower, builtin, nullable)
        } else if matches!(lower.as_str(), "self" | "parent") {
            Self::named(lower, false, false)
        } else {
            Self::named(scope.resolve(name), false, false)
        }
    }

    pub(super) fn for_contract(contract: &call_types::Contract, scope: &Context) -> Self {
        let mut groups: Vec<_> = contract
            .groups
            .iter()
            .map(|group| {
                if let [name] = group.as_slice() {
                    Self::declared_name(name, scope)
                } else {
                    Self::Intersection(
                        group
                            .iter()
                            .map(|atom| Self::declared_name(atom, scope))
                            .collect(),
                    )
                }
            })
            .collect();
        if groups.len() == 1 {
            return groups.remove(0);
        }
        if let [Self::Named { name, builtin, .. }, Self::Named {
            name: last,
            builtin: last_builtin,
            ..
        }] = groups.as_slice()
        {
            if last == "null" {
                return Self::named(name.clone(), *builtin, true);
            }
            if name == "null" {
                return Self::named(last.clone(), *last_builtin, true);
            }
        }
        let mut normalized = Vec::new();
        for entry in groups {
            if matches!(&entry, Self::Named { name, .. } if name == "iterable") {
                normalized.push(Self::named("Traversable", false, false));
                normalized.push(Self::named("array", true, false));
            } else {
                normalized.push(entry);
            }
        }
        normalized.sort_by_key(Self::rank);
        Self::Union(normalized)
    }

    fn rank(&self) -> usize {
        match self {
            Self::Named { name, .. } => BUILTIN_ORDER
                .iter()
                .position(|ty| *ty == name)
                .map_or(0, |index| index + 1),
            _ => 0,
        }
    }

    pub(super) fn allows_null(&self) -> bool {
        match self {
            Self::Named { nullable, .. } => *nullable,
            Self::Union(types) => types.iter().any(Self::allows_null),
            Self::Intersection(_) => false,
        }
    }

    pub(super) fn render(&self) -> String {
        self.render_with(&str::to_owned)
    }

    pub(super) fn render_with(&self, display_name: &impl Fn(&str) -> String) -> String {
        match self {
            Self::Named { name, nullable, .. } => {
                let display = display_name(name);
                if *nullable && !matches!(name.as_str(), "mixed" | "null") {
                    if display.contains('|') {
                        format!("{display}|null")
                    } else {
                        format!("?{display}")
                    }
                } else {
                    display
                }
            }
            Self::Intersection(types) => types.iter()
                .map(|ty| ty.render_with(display_name))
                .collect::<Vec<_>>()
                .join("&"),
            Self::Union(types) => types.iter()
                .map(|ty| {
                    let label = ty.render_with(display_name);
                    if matches!(ty, Self::Intersection(_)) {
                        format!("({label})")
                    } else {
                        label
                    }
                })
                .collect::<Vec<_>>()
                .join("|"),
        }
    }
}

impl Request {
    pub(super) fn named_reflected_type(
        &mut self,
        name: &str,
        builtin: bool,
        nullable: bool,
    ) -> R<V> {
        self.allocate_reflected_type(ReflectedType::named(name, builtin, nullable))
    }

    pub(super) fn allocate_reflected_type(&mut self, ty: ReflectedType) -> R<V> {
        let class = match ty {
            ReflectedType::Named { .. } => "ReflectionNamedType",
            ReflectedType::Intersection(_) => "ReflectionIntersectionType",
            ReflectedType::Union(_) => "ReflectionUnionType",
        };
        let id = self.reflect(class, &[])?;
        self.reflected_types.insert(id, ty);
        Ok(V::Object(id))
    }

    pub(super) fn reflected_return_type(&mut self, fun: &Function) -> R<V> {
        use call_types::ResultContract;
        let ty = match fun.result_contract.as_deref() {
            Some(ResultContract::Value(contract)) => {
                ReflectedType::for_contract(contract, &fun.ctx)
            }
            Some(ResultContract::Void) => ReflectedType::named("void", true, false),
            Some(ResultContract::Never) => ReflectedType::named("never", true, false),
            None => return Ok(V::Null),
        };
        self.allocate_reflected_type(ty)
    }

    pub(super) fn reflected_type_method(&mut self, id: ObjectId, method: &str) -> R<V> {
        let ty = self.reflected_types.get(&id).ok_or("reflected type")?;
        match (method, ty) {
            ("allowsNull", ty) => Ok(V::Bool(ty.allows_null())),
            ("__toString", ty) => text(&ty.render()),
            ("getName", ReflectedType::Named { name, .. }) => text(name),
            ("isBuiltin", ReflectedType::Named { builtin, .. }) => Ok(V::Bool(*builtin)),
            ("getTypes", ReflectedType::Union(types) | ReflectedType::Intersection(types)) => {
                let types = types.clone();
                let mut array = self.array();
                for ty in types {
                    array
                        .append(self.allocate_reflected_type(ty)?)
                        .map_err(|_| "reflection type count")?;
                }
                Ok(V::Array(array))
            }
            _ => Err(format!("Unsupported reflection type method {method}")),
        }
    }
}
