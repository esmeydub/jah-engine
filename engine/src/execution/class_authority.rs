//! Source-linked declaration metadata. Visibility is lexical authority, not a heap address.
use super::{Error, Heap, Limits, ParameterType, MAX_CLASSES, MAX_CLASS_NAME};
use crate::{ByteString, ObjectId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind { Concrete, Abstract, Interface, Final }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Visibility { Public, Protected, Private }
impl Visibility {
    pub(crate) fn permits(self, owner: usize, scope: Option<usize>, ancestors: &[u64]) -> bool {
        match self {
            Self::Public => true,
            Self::Private => scope == Some(owner),
            Self::Protected => scope.is_some_and(|s| {
                ancestors.get(s).is_some_and(|mask| mask & (1u64 << owner) != 0)
                    || ancestors.get(owner).is_some_and(|mask| mask & (1u64 << s) != 0)
            }),
        }
    }
    pub(crate) fn label(self) -> &'static [u8] {
        match self { Self::Public => b"public", Self::Protected => b"protected", Self::Private => b"private" }
    }
    pub(crate) fn rank(self) -> u8 { match self { Self::Public => 2, Self::Protected => 1, Self::Private => 0 } }
}
#[derive(Debug, Clone, Copy)]
pub(crate) struct Field {
    // Physical position in the class descriptor and all of its instances.
    pub(crate) slot: u8,
    pub(crate) readonly: bool,
    pub(crate) owner: usize,
    // The non-private declaration that established access for this field.
    // Redeclarations may replace its value and diagnostic owner, not its scope.
    pub(crate) prototype_owner: usize,
    pub(crate) visibility: Visibility,
    pub(crate) setter: Option<Visibility>,
    pub(crate) contract: Option<ParameterType>,
}
impl Field {
    pub(super) fn permits(self, scope: Option<usize>, ancestors: &[u64]) -> bool {
        let owner = if self.visibility == Visibility::Protected { self.prototype_owner } else { self.owner };
        self.visibility.permits(owner, scope, ancestors)
    }
}
#[derive(Debug)]
pub(crate) struct TypeInfo {
    pub(crate) declared: Vec<(ByteString, Visibility)>,
    pub(crate) readonly_class: bool,
    pub(crate) dynamic: bool,
    pub(crate) kind: Kind,
    pub(crate) interfaces: u64,
    // Same order as the immutable Class.properties descriptor.
    pub(crate) fields: Vec<Field>,
    pub(crate) constructor: Option<(usize, Visibility)>,
}
#[derive(Debug)]
pub(crate) struct Authority {
    pub(crate) types: Vec<TypeInfo>,
    pub(crate) method_visibility: Vec<Visibility>,
    pub(crate) method_prototypes: Vec<Option<usize>>,
}
impl Authority {
    pub(crate) fn empty() -> Self { Self { types: Vec::new(), method_visibility: Vec::new(), method_prototypes: Vec::new() } }
}
pub(super) fn field(
    heap: &Heap, id: ObjectId, name: &[u8], source: Option<super::trace::Source<'_>>,
    classes: &[super::Class], scope: Option<usize>,
) -> Result<Option<Field>, Error> {
    let Some(source) = source else { return Ok(None); };
    if source.layout.authority.types.is_empty() { return Ok(None); }
    let tag = heap.object_class(id)?;
    let Some(index) = usize::from(tag).checked_sub(1).filter(|&i| i < classes.len()) else { return Ok(None); };
    let info = source.layout.authority.types.get(index).ok_or(Error::InvalidProgram)?;
    let properties = &classes[index].properties;
    // Only classes with non-public or typed fields need this extra lookup.
    if info.fields.is_empty() { return Ok(None); }
    heap.charge_class_work(properties.len().checked_mul(1 + MAX_CLASS_NAME).ok_or(Error::ResourceLimit)?)?;
    // With a single declared slot there is no ambiguity between owners.
    // Keep the same name check, work charge and subsequent visibility check.
    if let ([(key, _)], [field]) = (properties.as_slice(), info.fields.as_slice()) {
        return Ok((key.as_bytes() == name).then_some(*field));
    }
    // The lexical owner always sees its own private slot. Otherwise,
    // resolve to the most derived declaration and let visibility decide.
    let mut selected = None;
    for ((key, _), field) in properties.iter().zip(&info.fields).rev() {
        if key.as_bytes() != name { continue; }
        if field.visibility == Visibility::Private && Some(field.owner) == scope {
            return Ok(Some(*field));
        }
        if selected.is_none() {
            selected = Some(*field);
            if scope.is_none() { break; }
        }
    }
    Ok(selected)
}
pub(super) fn scope(source: Option<super::trace::Source<'_>>, body: Option<usize>) -> Option<usize> {
    source.and_then(|s| s.layout.bodies.get(body?)).and_then(|b| b.class)
}
pub(super) fn method_access(source: Option<super::trace::Source<'_>>, function: usize,
    scope: Option<usize>, ancestors: &[u64]) -> Result<Option<(usize, Visibility)>, Error> {
    let Some(source) = source else { return Ok(None); };
    if source.layout.authority.method_visibility.is_empty() { return Ok(None); }
    let vis = *source.layout.authority.method_visibility.get(function).ok_or(Error::InvalidProgram)?;
    if vis == Visibility::Public { return Ok(None); }
    let owner = source.layout.bodies.get(function).and_then(|b| b.class).ok_or(Error::InvalidProgram)?;
    let prototype = source.layout.authority.method_prototypes.get(function).copied().flatten().ok_or(Error::InvalidProgram)?;
    let access_owner = if vis == Visibility::Protected { prototype } else { owner };
    Ok((!vis.permits(access_owner, scope, ancestors)).then_some((owner, vis)))
}
pub(crate) fn validate(authority: &Authority, classes: &[super::Class], parents: &[Option<usize>],
    functions: &[super::Function], bodies: &[super::trace::Body], limits: Limits) -> Result<(), Error> {
    if authority.types.is_empty() && authority.method_visibility.is_empty() && authority.method_prototypes.is_empty() { return Ok(()); }
    if authority.types.len() != classes.len() || classes.len() > MAX_CLASSES
        || authority.method_visibility.len() != functions.len() || authority.method_prototypes.len() != functions.len()
        || bodies.len() != functions.len() { return Err(Error::InvalidProgram); }
    // The linked metadata is private to the compiler, but its size and origins
    // are still checked before any instruction, including dead code, can run.
    let mut metadata = functions.len().checked_mul(std::mem::size_of::<Visibility>() + std::mem::size_of::<Option<usize>>())
        .ok_or(Error::ResourceLimit)?;
    metadata = metadata.checked_add(super::parameters::general_metadata(functions, limits)?).ok_or(Error::ResourceLimit)?;
    let mut ancestry = [0u64; MAX_CLASSES];
    for (i, info) in authority.types.iter().enumerate() {
        if info.declared.len()>super::MAX_CLASS_METHODS{return Err(Error::ResourceLimit);}
        for (method,_) in &info.declared{
            metadata=metadata.checked_add(super::classes::name_cost(method,limits)?).ok_or(Error::ResourceLimit)?;
        }
        let parent = parents.get(i).copied().flatten();
        if let Some(p) = parent {
            if p >= i || matches!(authority.types[p].kind, Kind::Interface | Kind::Final) || info.kind == Kind::Interface
                || authority.types[p].interfaces & !info.interfaces != 0 { return Err(Error::InvalidProgram); }
        }
        if info.interfaces & !((1u64 << i).wrapping_sub(1)) != 0 { return Err(Error::InvalidProgram); }
        for j in 0..i {
            if info.interfaces & (1u64 << j) != 0 && (authority.types[j].kind != Kind::Interface
                || authority.types[j].interfaces & !info.interfaces != 0) { return Err(Error::InvalidProgram); }
        }
        ancestry[i] = parent.map_or(0, |p| ancestry[p]) | (1u64 << i);
        metadata = metadata.checked_add(super::classes::class_name_cost(&classes[i].name, limits)?).ok_or(Error::ResourceLimit)?;
        metadata = metadata.checked_add(info.fields.len().checked_mul(std::mem::size_of::<Field>()).ok_or(Error::ResourceLimit)?)
            .ok_or(Error::ResourceLimit)?;
        for (name, value) in &classes[i].properties {
            metadata = metadata.checked_add(super::classes::linked_property_cost(name, value, limits, true)?).ok_or(Error::ResourceLimit)?;
        }
        for method in &classes[i].methods {
            metadata = metadata.checked_add(super::classes::name_cost(&method.name, limits)?).ok_or(Error::ResourceLimit)?;
        }
        if metadata > super::CLASS_METADATA_LIMIT { return Err(Error::ResourceLimit); }
        if info.kind == Kind::Interface && (!classes[i].properties.is_empty() || !classes[i].methods.is_empty() || info.constructor.is_some()) {
            return Err(Error::InvalidProgram);
        }
        if !info.fields.is_empty() && info.fields.len() != classes[i].properties.len() { return Err(Error::InvalidProgram); }
        if info.fields.is_empty() && classes[i].properties.iter().any(|(_,v)|matches!(v,super::Value::Undefined)) { return Err(Error::InvalidProgram); }
        for (slot, (name, _)) in classes[i].properties.iter().enumerate() {
            if info.fields.get(slot).is_some_and(|f| usize::from(f.slot) != slot) {
                return Err(Error::InvalidProgram);
            }
            // Repeated spellings are legal only after an inherited private
            // slot and only when the following declaration has a new owner.
            for (previous, (prior, _)) in classes[i].properties[..slot].iter().enumerate() {
                if prior.as_bytes() == name.as_bytes() {
                    let before = info.fields.get(previous).ok_or(Error::InvalidProgram)?;
                    let after = info.fields.get(slot).ok_or(Error::InvalidProgram)?;
                    if before.visibility != Visibility::Private || before.owner >= after.owner {
                        return Err(Error::InvalidProgram);
                    }
                }
            }
        }
        for (field, (name, value)) in info.fields.iter().zip(&classes[i].properties) {
            if field.setter.is_some_and(|v|field.contract.is_none() || v.rank()>field.visibility.rank()) {return Err(Error::InvalidProgram);}
            if field.owner > i || ancestry[i] & (1u64 << field.owner) == 0 { return Err(Error::InvalidProgram); }
            if field.prototype_owner > field.owner || ancestry[field.owner] & (1u64 << field.prototype_owner) == 0
                || field.visibility == Visibility::Private && field.prototype_owner != field.owner { return Err(Error::InvalidProgram); }
            if field.prototype_owner != field.owner {
                let origin = field.prototype_owner;
                let index = classes[origin].properties.iter().rposition(|(key,_)|key.as_bytes()==name.as_bytes())
                    .ok_or(Error::InvalidProgram)?;
                if authority.types[origin].fields.get(index).is_some_and(|f|f.prototype_owner!=origin || f.visibility==Visibility::Private) {
                    return Err(Error::InvalidProgram);
                }
            }
            if matches!(value,super::Value::Undefined) {
                if field.contract.is_none() { return Err(Error::InvalidProgram); }
            } else if field.contract.is_some_and(|c| !c.matches_exactly(value)) { return Err(Error::InvalidProgram); }
        }
        if let Some((owner, _)) = info.constructor {
            if owner > i || ancestry[i] & (1u64 << owner) == 0 { return Err(Error::InvalidProgram); }
        }
        if classes[i].name.len() > limits.string_bytes { return Err(Error::ResourceLimit); }
    }
    for (function, body) in bodies.iter().enumerate() {
        let visibility = authority.method_visibility[function];
        let prototype = authority.method_prototypes[function];
        let Some(owner) = body.class else {
            if prototype.is_some() || visibility != Visibility::Public { return Err(Error::InvalidProgram); }
            continue;
        };
        let prototype = prototype.ok_or(Error::InvalidProgram)?;
        if owner >= classes.len() || prototype > owner || ancestry[owner] & (1u64 << prototype) == 0
            || authority.types[owner].kind == Kind::Interface || visibility == Visibility::Private && prototype != owner {
            return Err(Error::InvalidProgram);
        }
        if !body.is_static && !classes[owner].methods.iter().any(|method|method.function==function && method.name.as_bytes().eq_ignore_ascii_case(body.name.as_bytes())) {
            return Err(Error::InvalidProgram);
        }
        if prototype != owner {
            let origin = bodies.iter().enumerate().find(|(_,origin)| {
                origin.class==Some(prototype) && origin.name.as_bytes().eq_ignore_ascii_case(body.name.as_bytes())
            });
            if let Some((id, origin)) = origin {
                if origin.is_static!=body.is_static || authority.method_visibility[id]==Visibility::Private
                    || authority.method_prototypes[id]!=Some(prototype) { return Err(Error::InvalidProgram); }
            } else if authority.types[prototype].kind!=Kind::Abstract {
                // An abstract declaration has no executable body to inspect.
                return Err(Error::InvalidProgram);
            }
        }
    }
    Ok(())
}

pub(super) fn validate_static_access(main: &[super::Instruction], functions: &[super::Function], bodies: &[super::trace::Body]) -> Result<(), Error> {
    for code in std::iter::once(main).chain(functions.iter().map(|function|function.code.as_slice())) {
        for instruction in code {
            match instruction {
                super::Instruction::StaticMethodAccess {function} => {
                    if !bodies.get(*function).is_some_and(|body|body.class.is_some() && body.is_static) { return Err(Error::InvalidProgram); }
                },
                super::Instruction::CreateClosure {function,..} => {
                    // Only compiler-created anonymous bodies are valid closure
                    // targets. Neither named functions nor methods gain access
                    // through an environment carrying an object identity.
                    if !bodies.get(*function).is_some_and(|body|body.class.is_none()
                        && !body.is_static && body.name.as_bytes() == b"{closure}") {
                        return Err(Error::InvalidProgram);
                    }
                },
                _ => {},
            }
        }
    }
    Ok(())
}

pub(super) fn write_error(source: super::trace::Source<'_>,field:Field,scope:Option<usize>,ancestors:&[u64],
    operation:&[u8],member:&[u8],limit:usize)->Result<Option<ByteString>,Error>{
    let Some(set)=field.setter else{return Ok(None)};
    let owner=if set==Visibility::Protected {field.prototype_owner}else{field.owner};
    if set.permits(owner,scope,ancestors){return Ok(None)}
    let name=source.layout.classes.get(field.owner).ok_or(Error::InvalidProgram)?.as_bytes();
    let caller=scope.and_then(|s|source.layout.classes.get(s)).map_or(b"global scope".as_slice(),ByteString::as_bytes);
    Ok(Some(ByteString::from_slices(&[b"Cannot ",operation,b" ",set.label(),if field.readonly {b"(set) readonly property ".as_slice()}else{b"(set) property "},name,b"::$",member,
        if scope.is_some(){b" from scope "}else{b" from "},caller],limit,limit)?))
}

pub(super) fn access_message(source: super::trace::Source<'_>, owner: usize, vis: Visibility,
    member: &[u8], method: bool, scope: Option<usize>, limit: usize) -> Result<ByteString, Error> {
    let name = source.layout.classes.get(owner).ok_or(Error::InvalidProgram)?.as_bytes();
    let caller = scope.and_then(|s| source.layout.classes.get(s));
    let caller = caller.map_or(b"global scope".as_slice(), ByteString::as_bytes);
    if method {
        Ok(ByteString::from_slices(&[b"Call to ", vis.label(), if member.eq_ignore_ascii_case(b"__construct") { b" ".as_slice() } else { b" method " }, name, b"::", member, b"() from ",
            if scope.is_some() { b"scope ".as_slice() } else { b"" },
            caller], limit, limit)?)
    } else {
        Ok(ByteString::from_slices(&[b"Cannot access ", vis.label(), b" property ", name, b"::$", member], limit, limit)?)
    }
}
