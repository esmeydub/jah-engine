//! Source declaration linking. Subtyping never uses weak value coercion.
//! The type graph and immutable contracts are bounded independently of VM frames.
use super::{classes::{self, ClassPlan, MethodPlan}, err, CompileError, Parser};
use crate::execution::{class_authority::{Kind, Visibility}, return_types::{Atom, Builtin, ReturnType}, MAX_CLASSES, MAX_CLASS_METHODS};
use crate::{ByteString, Value};

const WORK_LIMIT: usize = 64 * 1024 * 1024;
const TEXT_LIMIT: usize = 8192;
type MethodId = (usize, usize);

#[derive(Clone, Copy)]
enum Relation<'a> { Yes, No, Unknown(&'a [u8]) }

fn charge(work: &mut usize, amount: usize, pos: usize) -> Result<(), CompileError> {
    *work = work.checked_sub(amount).ok_or_else(|| err(pos, "method contract work limit"))?;
    Ok(())
}

fn class_index(plans: &[ClassPlan<'_>], name: &[u8], work: &mut usize, pos: usize) -> Result<Option<usize>, CompileError> {
    for (index, plan) in plans.iter().enumerate() {
        charge(work, 1 + plan.name.len().max(name.len()), pos)?;
        if plan.name.eq_ignore_ascii_case(name) { return Ok(Some(index)); }
    }
    Ok(None)
}

fn builtin_class(name: &[u8]) -> bool {
    crate::execution::CatchTypes::for_class(name) != crate::execution::CatchTypes::default()
        || [b"stdClass".as_slice(), b"Stringable", b"Traversable", b"Iterator", b"IteratorAggregate"]
            .iter().any(|known| known.eq_ignore_ascii_case(name))
}

fn builtin_subclass(child: &[u8], parent: &[u8]) -> bool {
    let a = crate::execution::CatchTypes::for_class(child);
    let b = crate::execution::CatchTypes::for_class(parent);
    if a != crate::execution::CatchTypes::default() {
        if parent.eq_ignore_ascii_case(b"Stringable") { return true; }
        if b != crate::execution::CatchTypes::default() { return b.union(a) == b; }
    }
    parent.eq_ignore_ascii_case(b"Traversable")
        && (child.eq_ignore_ascii_case(b"Iterator") || child.eq_ignore_ascii_case(b"IteratorAggregate"))
}

fn atom_subtype<'a>(child: &'a Atom, parent: &'a Atom, plans: &[ClassPlan<'_>],
    ancestors: &[u64; MAX_CLASSES], work: &mut usize, pos: usize) -> Result<Relation<'a>, CompileError> {
    use Builtin::{Bool, False, Mixed, Never, Object, True, Void};
    charge(work, 1, pos)?;
    if matches!(child, Atom::Builtin(Never)) { return Ok(Relation::Yes); }
    if matches!(parent, Atom::Builtin(Mixed)) && !matches!(child, Atom::Builtin(Void)) { return Ok(Relation::Yes); }
    match (child, parent) {
        (Atom::Builtin(a), Atom::Builtin(b)) => Ok(if a == b || (*b == Bool && matches!(a, True | False)) { Relation::Yes } else { Relation::No }),
        (Atom::Class(_), Atom::Builtin(Object)) => Ok(Relation::Yes),
        (Atom::Class(a), Atom::Class(b)) => {
            let a = a.as_bytes(); let b = b.as_bytes();
            charge(work, 1 + a.len().max(b.len()), pos)?;
            if a.eq_ignore_ascii_case(b) || builtin_subclass(a, b) { return Ok(Relation::Yes); }
            let child = class_index(plans, a, work, pos)?;
            let parent = class_index(plans, b, work, pos)?;
            if child.is_some_and(|index| ancestors[index] == 0) {
                return Ok(Relation::Unknown(a));
            }
            if parent.is_some_and(|index| ancestors[index] == 0) {
                return Ok(Relation::Unknown(b));
            }
            if let (Some(child), Some(parent)) = (child, parent) {
                return Ok(if ancestors[child] & (1u64 << parent) != 0 { Relation::Yes } else { Relation::No });
            }
            if child.is_none() && !builtin_class(a) { return Ok(Relation::Unknown(a)); }
            if parent.is_none() && !builtin_class(b) { return Ok(Relation::Unknown(b)); }
            Ok(Relation::No)
        }
        _ => Ok(Relation::No),
    }
}

fn clause_subtype<'a>(child: &'a [Atom], parent: &'a [Atom], plans: &[ClassPlan<'_>],
    ancestors: &[u64; MAX_CLASSES], work: &mut usize, pos: usize) -> Result<Relation<'a>, CompileError> {
    let mut unknown = None;
    for requirement in parent {
        let mut proven = false;
        let mut unresolved = None;
        for offered in child {
            match atom_subtype(offered, requirement, plans, ancestors, work, pos)? {
                Relation::Yes => { proven = true; break; }
                Relation::Unknown(name) => { unresolved.get_or_insert(name); }
                Relation::No => {}
            }
        }
        if !proven {
            if let Some(name) = unresolved { unknown.get_or_insert(name); }
            else { return Ok(Relation::No); }
        }
    }
    Ok(unknown.map_or(Relation::Yes, Relation::Unknown))
}

fn return_subtype<'a>(child: &'a ReturnType, parent: &'a ReturnType, plans: &[ClassPlan<'_>],
    ancestors: &[u64; MAX_CLASSES], work: &mut usize, pos: usize) -> Result<Relation<'a>, CompileError> {
    let mut unknown = None;
    for source in &child.clauses {
        let mut proven = false;
        let mut unresolved = None;
        for target in &parent.clauses {
            match clause_subtype(source, target, plans, ancestors, work, pos)? {
                Relation::Yes => { proven = true; break; }
                Relation::Unknown(name) => { unresolved.get_or_insert(name); }
                Relation::No => {}
            }
        }
        if !proven {
            if let Some(name) = unresolved { unknown.get_or_insert(name); }
            else { return Ok(Relation::No); }
        }
    }
    Ok(unknown.map_or(Relation::Yes, Relation::Unknown))
}

fn parameter_subtype<'a>(child: Option<&'a ReturnType>, parent: Option<&'a ReturnType>, plans: &[ClassPlan<'_>],
    ancestors: &[u64; MAX_CLASSES], work: &mut usize, pos: usize) -> Result<Relation<'a>, CompileError> {
    let Some(parent) = parent else { return Ok(Relation::Yes); };
    // An absent annotation and explicit mixed have the same parameter domain.
    if super::return_types::is_builtin(parent, Builtin::Mixed) { return Ok(Relation::Yes); }
    let Some(child) = child else { return Ok(Relation::No); };
    return_subtype(child, parent, plans, ancestors, work, pos)
}

fn compatible<'a>(child: &'a MethodPlan<'_>, parent: &'a MethodPlan<'_>, plans: &[ClassPlan<'_>],
    ancestors: &[u64; MAX_CLASSES], work: &mut usize, pos: usize) -> Result<Relation<'a>, CompileError> {
    charge(work, 1 + child.params + parent.params, pos)?;
    if child.is_static != parent.is_static || child.required > parent.required || child.params < parent.params {
        return Ok(Relation::No);
    }
    let parent_mask = if parent.params == 32 { u32::MAX } else { (1u32 << parent.params) - 1 };
    let offset = usize::from(!child.is_static);
    if ((child.ref_mask >> offset) ^ (parent.ref_mask >> offset)) & parent_mask != 0 { return Ok(Relation::No); }
    // A caller satisfying the parent's parameter contract must also satisfy the child.
    let mut unresolved = None;
    for index in 0..parent.params {
        match parameter_subtype(parent.parameter_contracts[index].as_ref(), child.parameter_contracts[index].as_ref(), plans, ancestors, work, pos)? {
            Relation::Yes => {},
            Relation::No => return Ok(Relation::No),
            Relation::Unknown(name) => { unresolved.get_or_insert(name); },
        }
    }
    let relation = match (&child.return_contract, &parent.return_contract) {
        (_, None) => Relation::Yes,
        (None, Some(_)) => Relation::No,
        (Some(child), Some(parent)) => return_subtype(child, parent, plans, ancestors, work, pos)?,
    };
    Ok(match relation {
        Relation::No => Relation::No,
        Relation::Unknown(name) => Relation::Unknown(unresolved.unwrap_or(name)),
        Relation::Yes => unresolved.map_or(Relation::Yes, Relation::Unknown),
    })
}

fn resolve(plans: &[ClassPlan<'_>], class: usize, name: &[u8]) -> Option<MethodId> {
    classes::resolve_method(plans, class, name).and_then(|(owner, found)| {
        plans[owner].methods.iter().position(|m| m.declaration == found.declaration).map(|index| (owner, index))
    })
}

fn append(text: &mut Vec<u8>, bytes: &[u8], pos: usize) -> Result<(), CompileError> {
    crate::memory::reserve(text, bytes.len(), TEXT_LIMIT).map_err(|_| err(pos, "method signature capacity"))?;
    text.extend_from_slice(bytes);
    Ok(())
}

fn signature(parser: &mut Parser<'_>, (owner, index): MethodId, pos: usize) -> Result<Vec<u8>, CompileError> {
    let method = &parser.class_plans[owner].methods[index];
    let (name, count, names, defaults, mask) = (method.name, method.params, method.names, method.defaults,
        method.ref_mask >> usize::from(!method.is_static));
    let types: [Option<ByteString>; crate::execution::MAX_ARGS] =
        std::array::from_fn(|parameter| method.parameter_signatures[parameter].as_ref().map(ByteString::share));
    let return_text = method.return_signature.as_ref().map(ByteString::share);
    let class_name = parser.class_plans[owner].name;
    let scope_parent = parser.class_plans[owner].parent.map(|id|parser.class_plans[id].name);
    let bind = |ty:&[u8]| if ty.eq_ignore_ascii_case(b"self"){Some(class_name)}else if ty.eq_ignore_ascii_case(b"parent"){scope_parent}else{None};
    let mut text = Vec::new();
    for part in [class_name, b"::", name, b"("] { append(&mut text, part, pos)?; }
    for parameter in 0..count {
        if parameter != 0 { append(&mut text, b", ", pos)?; }
        if let Some(contract) = &types[parameter] { append(&mut text, bind(contract.as_bytes()).unwrap_or(contract.as_bytes()), pos)?; append(&mut text, b" ", pos)?; }
        if mask & (1u32 << parameter) != 0 { append(&mut text, b"&", pos)?; }
        append(&mut text, b"$", pos)?;
        append(&mut text, names[parameter].ok_or_else(|| err(pos, "missing method parameter name"))?, pos)?;
        if let Some(token) = defaults[parameter] {
            append(&mut text, b" = ", pos)?;
            let value = parser.declared_default(token)?;
            match value {
                Value::Null => append(&mut text, b"null", pos)?,
                Value::Bool(value) => append(&mut text, if value { b"true" } else { b"false" }, pos)?,
                Value::Int(value) => crate::execution::append_integer(&mut text, value, TEXT_LIMIT).map_err(|_| err(pos, "method signature capacity"))?,
                Value::Float(value) => crate::execution::append_float(&mut text, value, TEXT_LIMIT).map_err(|_| err(pos, "method signature capacity"))?,
                Value::Bytes(value) => { append(&mut text, b"'", pos)?; let raw=value.as_bytes();
                    append(&mut text, &raw[..raw.len().min(10)], pos)?;
                    if raw.len()>10 { append(&mut text,b"...",pos)?; } append(&mut text, b"'", pos)?; }
                _ => return Err(err(pos, "method default diagnostic unsupported")),
            }
        }
    }
    append(&mut text, b")", pos)?;
    if let Some(return_text) = return_text { append(&mut text, b": ", pos)?; append(&mut text, bind(return_text.as_bytes()).unwrap_or(return_text.as_bytes()), pos)?; }
    Ok(text)
}

fn check_signature(parser: &mut Parser<'_>, child: MethodId, parent: MethodId,
    ancestors: &[u64; MAX_CLASSES], work: &mut usize) -> Result<(), CompileError> {
    let pos = parser.ts[parser.class_plans[child.0].methods[child.1].declaration].pos;
    let relation = compatible(&parser.class_plans[child.0].methods[child.1], &parser.class_plans[parent.0].methods[parent.1],
        &parser.class_plans, ancestors, work, pos)?;
    let unknown = match relation {
        Relation::Yes => return Ok(()),
        Relation::No => None,
        Relation::Unknown(name) => Some(ByteString::from_bytes(name, TEXT_LIMIT).map_err(|_| err(pos, "method type name capacity"))?),
    };
    let child = signature(parser, child, pos)?;
    let parent = signature(parser, parent, pos)?;
    Err(if let Some(unknown) = unknown {
        parser.declaration_error(pos, false, &[b"Could not check compatibility between ", &child, b" and ", &parent,
            b", because class ", unknown.as_bytes(), b" is not available"])
    } else {
        parser.declaration_error(pos, false, &[b"Declaration of ", &child, b" must be compatible with ", &parent])
    })
}

fn check_modifiers(parser: &mut Parser<'_>, child: MethodId, parent: MethodId) -> Result<(), CompileError> {
    let a = &parser.class_plans[child.0].methods[child.1];
    let b = &parser.class_plans[parent.0].methods[parent.1];
    let pos = parser.ts[a.declaration].pos;
    let child_class = parser.class_plans[child.0].name;
    let parent_class = parser.class_plans[parent.0].name;
    if b.is_final {
        let mut problem=parser.declaration_error(pos, false, &[b"Cannot override final method ", parent_class, b"::", b.name, b"()"]);
        if parser.linking && parser.declaration.is_some(){problem.message="final method override";}
        return Err(problem);
    }
    if a.visibility.rank() < b.visibility.rank() {
        return Err(parser.declaration_error(pos, false, &[b"Access level to ", child_class, b"::", a.name, b"() must be ",
            b.visibility.label(), b" (as in class ", parent_class, b")", if b.visibility == Visibility::Protected { b" or weaker".as_slice() } else { b"" }]));
    }
    if a.is_static != b.is_static {
        return Err(parser.declaration_error(pos, false, &[b"Cannot make ", if b.is_static { b"static".as_slice() } else { b"non static" },
            b" method ", parent_class, b"::", b.name, b"() ", if a.is_static { b"static".as_slice() } else { b"non static" }, b" in class ", child_class]));
    }
    if a.is_abstract && !b.is_abstract {
        return Err(parser.declaration_error(pos, false, &[b"Cannot make non abstract method ", parent_class, b"::", b.name, b"() abstract in class ", child_class]));
    }
    Ok(())
}

fn add_obligation(plans: &[ClassPlan<'_>], obligations: &mut Vec<MethodId>, id: MethodId, pos: usize) -> Result<(), CompileError> {
    let name = plans[id.0].methods[id.1].name;
    if obligations.iter().any(|&(owner, index)| plans[owner].methods[index].name.eq_ignore_ascii_case(name)) { return Ok(()); }
    crate::memory::reserve(obligations, 1, MAX_CLASS_METHODS).map_err(|_| err(pos, "abstract method obligation capacity"))?;
    obligations.push(id);
    Ok(())
}

// A forward class can participate in a declaration check once its own
// inheritance chain can link without the declaration currently being checked.
fn available_ancestry(
    plans: &[ClassPlan<'_>],
    complete: &[u64; MAX_CLASSES],
    checking: usize,
    work: &mut usize,
    pos: usize,
) -> Result<[u64; MAX_CLASSES], CompileError> {
    let mut available = *complete;
    for index in checking + 1..plans.len() {
        let mut current = index;
        loop {
            charge(work, 1, pos)?;
            if current < checking {
                break;
            }
            let plan = &plans[current];
            if current == checking || plan.interfaces != 0 || plan.kind == Kind::Interface {
                available[index] = 0;
                break;
            }
            let Some(parent) = plan.parent else { break };
            current = parent;
        }
    }
    Ok(available)
}

fn abstract_constructor_contract(plans: &[ClassPlan<'_>], mut owner: usize, name: &[u8]) -> Option<MethodId> {
    loop {
        if let Some(index) = plans[owner].methods.iter().position(|method| {
            method.is_abstract && method.visibility != Visibility::Private
                && method.name.eq_ignore_ascii_case(name)
        }) {
            return Some((owner, index));
        }
        owner = plans[owner].parent?;
    }
}

/// Parse every method annotation exactly once before bodies take ownership of
/// runtime contracts. Abstract declarations retain their contracts for linking.
pub(super) fn link(parser: &mut Parser<'_>) -> Result<(), CompileError> {
    let mut ancestors = [0u64; MAX_CLASSES];
    for (class, plan) in parser.class_plans.iter().enumerate() {
        ancestors[class] = plan.parent.map_or(0, |parent| ancestors[parent]) | plan.interfaces | (1u64 << class);
    }
    for owner in 0..parser.class_plans.len() {
        parser.lexical_class = Some(owner);
        parser.method_body = true;
        for index in 0..parser.class_plans[owner].methods.len() {
            let method = &parser.class_plans[owner].methods[index];
            let pos = parser.ts[method.declaration].pos;
            if method.visibility == Visibility::Private && method.is_final && !method.name.eq_ignore_ascii_case(crate::execution::classes::CONSTRUCTOR_NAME) {
                return Err(err(pos, "final private method requires compile warning support"));
            }
            let spans = method.parameter_spans;
            let defaults = method.defaults;
            let names = method.names;
            let count = method.params;
            for parameter in 0..count {
                let Some((start, end)) = spans[parameter] else { continue; };
                parser.at = start;
                let (contract, signature) = super::return_types::parse_parameter(parser, pos)?;
                if parser.at != end { return Err(parser.error("method parameter signature mismatch")); }
                parser.class_metadata(super::parameters::metadata_cost(&contract, signature.len(), pos)?)?;
                if let Some(token) = defaults[parameter] {
                    let value = parser.declared_default(token)?;
                    let parameter_pos = parser.ts[start].pos;
                    super::parameters::validate_default(parser, &contract, &value,
                        names[parameter].ok_or_else(|| err(pos, "method parameter name missing"))?, pos, parameter_pos)?;
                }
                parser.class_plans[owner].methods[index].parameter_contracts[parameter] = Some(contract);
                parser.class_plans[owner].methods[index].parameter_signatures[parameter] = Some(signature);
            }
            let method = &parser.class_plans[owner].methods[index];
            if !method.has_return_type { continue; }
            if method.name.eq_ignore_ascii_case(crate::execution::classes::CONSTRUCTOR_NAME) {
                return Err(parser.declaration_error(pos, false, &[b"Method ", parser.class_plans[owner].name, b"::", method.name, b"() cannot declare a return type"]));
            }
            let end = method.signature_end;
            parser.at = method.return_type_start() + 1;
            let (contract, signature) = super::return_types::parse_method(parser)?;
            if parser.at != end { return Err(parser.error("method return signature mismatch")); }
            let cost = contract.clauses.iter().try_fold(32usize + contract.display.len() + signature.len(), |cost, clause| {
                clause.iter().try_fold(cost.checked_add(24).ok_or_else(|| err(pos, "method type metadata limit"))?, |cost, atom| {
                    cost.checked_add(24 + match atom { Atom::Class(name) => name.len(), Atom::Builtin(_) => 0 })
                        .ok_or_else(|| err(pos, "method type metadata limit"))
                })
            })?;
            parser.class_metadata(cost)?;
            parser.class_plans[owner].methods[index].return_contract = Some(contract);
            parser.class_plans[owner].methods[index].return_signature = Some(signature);
        }
    }
    parser.at = 0;
    parser.lexical_class = None;
    parser.method_body = false;
    let mut work = WORK_LIMIT;
    for class in 0..parser.class_plans.len() {
        let pos = parser.ts[parser.class_plans[class].declaration].pos;
        let available = available_ancestry(&parser.class_plans, &ancestors, class, &mut work, pos)?;
        let concrete = matches!(parser.class_plans[class].kind, Kind::Concrete | Kind::Final);
        let parent = parser.class_plans[class].parent;
        if let Some(parent) = parent {
            for index in 0..parser.class_plans[class].methods.len() {
                let name = parser.class_plans[class].methods[index].name;
                let Some(base) = resolve(&parser.class_plans, parent, name) else { continue; };
                let method = &parser.class_plans[base.0].methods[base.1];
                let constructor = name.eq_ignore_ascii_case(crate::execution::classes::CONSTRUCTOR_NAME);
                if method.visibility == Visibility::Private && !(constructor && method.is_final) {
                    let child = &parser.class_plans[class].methods[index];
                    if child.is_abstract {
                        // Callable resolution retains executable bodies only.
                        // An abstract homonym must not expose the ancestor's
                        // private body as the effective descendant declaration.
                        return Err(err(parser.ts[child.declaration].pos,
                            "abstract method hiding private ancestor requires declaration-aware callable metadata"));
                    }
                    continue;
                }
                // A concrete constructor is free to change its own signature,
                // but an abstract declaration can impose a continuing contract.
                if constructor && !method.is_abstract && !method.is_final {
                    if let Some(contract) = abstract_constructor_contract(&parser.class_plans, parent, name) {
                        check_signature(parser, (class, index), contract, &available, &mut work)?;
                    }
                    continue;
                }
                let compare_signature = !constructor || method.is_abstract;
                check_modifiers(parser, (class, index), base)?;
                if compare_signature { check_signature(parser, (class, index), base, &available, &mut work)?; }
            }
        }
        let mut obligations = Vec::new();
        for (owner, method) in classes::effective_methods(&parser.class_plans, class) {
            if method.is_abstract {
                let index = parser.class_plans[owner].methods.iter().position(|m| m.declaration == method.declaration)
                    .ok_or_else(|| err(pos, "abstract method link mismatch"))?;
                add_obligation(&parser.class_plans, &mut obligations, (owner, index), pos)?;
            }
        }
        let mut interface_requirements: Vec<MethodId> = Vec::new();
        for interface in 0..class {
            if parser.class_plans[class].interfaces & (1u64 << interface) == 0 { continue; }
            for index in 0..parser.class_plans[interface].methods.len() {
                charge(&mut work, (MAX_CLASS_METHODS + 1) * (crate::execution::MAX_CLASS_NAME + 1), pos)?;
                let name = parser.class_plans[interface].methods[index].name;
                let requirement = (interface, index);
                if let Some(implementation) = resolve(&parser.class_plans, class, name) {
                    check_modifiers(parser, implementation, requirement)?;
                    check_signature(parser, implementation, requirement, &available, &mut work)?;
                    if parser.class_plans[implementation.0].methods[implementation.1].is_abstract {
                        add_obligation(&parser.class_plans, &mut obligations, implementation, pos)?;
                    }
                } else {
                    if let Some(&previous) = interface_requirements.iter().find(|&&(owner, method)| parser.class_plans[owner].methods[method].name.eq_ignore_ascii_case(name)) {
                        let a = &parser.class_plans[previous.0].methods[previous.1];
                        let b = &parser.class_plans[interface].methods[index];
                        // With no implementation to reconcile the contracts, only
                        // identical/bidirectionally substitutable inherited signatures
                        // are linked. Incompatible abstract combinations stay explicit.
                        let forward = compatible(a, b, &parser.class_plans, &available, &mut work, pos)?;
                        let backward = compatible(b, a, &parser.class_plans, &available, &mut work, pos)?;
                        if !matches!((forward, backward), (Relation::Yes, Relation::Yes)) {
                            return Err(err(pos, "inherited interface signatures need an explicit compatible declaration"));
                        }
                    }
                    add_obligation(&parser.class_plans, &mut obligations, requirement, pos)?;
                }
                crate::memory::reserve(&mut interface_requirements, 1, crate::execution::MAX_FUNCTIONS)
                    .map_err(|_| err(pos, "interface requirement capacity"))?;
                interface_requirements.push(requirement);
            }
        }
        if concrete && !obligations.is_empty() {
            let mut message = Vec::new();
            append(&mut message, b"Class ", pos)?;
            append(&mut message, parser.class_plans[class].name, pos)?;
            append(&mut message, b" contains ", pos)?;
            crate::execution::append_integer(&mut message, obligations.len() as i64, TEXT_LIMIT).map_err(|_| err(pos, "abstract method message capacity"))?;
            append(&mut message, if obligations.len() == 1 { b" abstract method".as_slice() } else { b" abstract methods" }, pos)?;
            append(&mut message, b" and must therefore be declared abstract or implement the remaining methods (", pos)?;
            for (offset, &(owner, method)) in obligations.iter().take(3).enumerate() {
                if offset != 0 { append(&mut message, b", ", pos)?; }
                append(&mut message, parser.class_plans[owner].name, pos)?;
                append(&mut message, b"::", pos)?;
                append(&mut message, parser.class_plans[owner].methods[method].name, pos)?;
            }
            if obligations.len() > 3 { append(&mut message, b", ...", pos)?; }
            append(&mut message, b")", pos)?;
            return Err(parser.declaration_error(pos, false, &[&message]));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scalar(kind: Builtin, nullable: bool) -> ReturnType {
        let mut clauses = vec![vec![Atom::Builtin(kind)]];
        if nullable { clauses.push(vec![Atom::Builtin(Builtin::Null)]); }
        ReturnType { clauses, display: ByteString::from_bytes(b"test", TEXT_LIMIT).unwrap() }
    }
    #[test]
    fn scalar_subtyping_does_not_confuse_coercion_and_inclusion() {
        let int = scalar(Builtin::Int, false);
        let nullable_int = scalar(Builtin::Int, true);
        let null = scalar(Builtin::Null, false);
        let float = scalar(Builtin::Float, false);
        let mixed = scalar(Builtin::Mixed, false);
        let subtype = |child, parent| {
            let mut work = WORK_LIMIT;
            matches!(parameter_subtype(child, parent, &[], &[0; MAX_CLASSES], &mut work, 0), Ok(Relation::Yes))
        };
        assert!(subtype(Some(&int), Some(&nullable_int)));
        assert!(!subtype(Some(&nullable_int), Some(&int)));
        assert!(subtype(Some(&null), Some(&nullable_int)));
        assert!(!subtype(Some(&int), Some(&float)));
        assert!(subtype(Some(&int), None));
        assert!(!subtype(None, Some(&nullable_int)));
        assert!(subtype(None, Some(&mixed)));
        assert!(subtype(Some(&mixed), None));
    }
    #[test]
    fn dnf_proof_is_not_made_vacuously_from_missing_classes() {
        let atom = |name: &[u8]| Atom::Class(ByteString::from_bytes(name, TEXT_LIMIT).unwrap());
        let mut work = WORK_LIMIT;
        let ancestry = [0; MAX_CLASSES];
        let offered = [atom(b"Missing"), atom(b"Traversable")];
        assert!(matches!(clause_subtype(&offered, &[atom(b"Traversable")], &[], &ancestry, &mut work, 0), Ok(Relation::Yes)));
        assert!(matches!(clause_subtype(&[atom(b"Missing")], &[atom(b"Other")], &[], &ancestry, &mut work, 0), Ok(Relation::Unknown(b"Missing"))));
        assert!(matches!(clause_subtype(&[Atom::Builtin(Builtin::Int)], &[Atom::Builtin(Builtin::Float)], &[], &ancestry, &mut work, 0), Ok(Relation::No)));
        let mut empty = 0;
        assert!(clause_subtype(&offered, &[atom(b"Traversable")], &[], &ancestry, &mut empty, 0).is_err());
    }
}
