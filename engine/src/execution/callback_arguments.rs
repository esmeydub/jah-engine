//! Bounded, explicit binding for dynamic PHP argument tables.
//! Does not reimplement VM frames, own heap identities, or bypass reference rules.
use super::{Error, Function, Limits, MAX_ARGS, scalar, trace::Body};
use crate::{ByteString, PhpArray, Value};

/// The receiver (when present) occupies a fixed slot before declared formals.
/// Defaults cover only the trailing fixed formals, never the receiver.
fn required_end(formal_count: usize, receiver_offset: usize, defaults: &[Value]) -> Result<usize, Error> {
    if receiver_offset > formal_count || formal_count > MAX_ARGS {
        return Err(Error::InvalidProgram);
    }
    let required = formal_count.checked_sub(defaults.len()).ok_or(Error::InvalidProgram)?;
    if required < receiver_offset { return Err(Error::InvalidProgram); }
    Ok(required)
}

/// Validate linked defaults once, before entering the VM. In particular a
/// compiled Program executed with a stricter string limit must not bypass it
/// by materializing metadata rather than a Const instruction.
pub(super) fn validate_metadata(functions: &[Function], bodies: &[Body], limits: Limits) -> Result<(), Error> {
    if functions.len() != bodies.len() { return Err(Error::InvalidProgram); }
    for (function, body) in functions.iter().zip(bodies) {
        if body.params != function.params || body.parameter_names.len() != function.params {
            return Err(Error::InvalidProgram);
        }
        let fixed = function.params.checked_sub(usize::from(body.variadic)).ok_or(Error::InvalidProgram)?;
        if function.params > MAX_ARGS || (body.variadic
            && (body.class.is_some() || function.ref_mask & (1u32 << fixed) != 0)) {
            return Err(Error::InvalidProgram);
        }
        let receiver = usize::from(body.class.is_some() && !body.is_static);
        let required = required_end(fixed, receiver, &body.parameter_defaults)?;
        for (index, value) in body.parameter_defaults.iter().enumerate() {
            let slot = required.checked_add(index).ok_or(Error::InvalidProgram)?;
            if !scalar(value) || function.ref_mask & (1u32 << slot) != 0 {
                return Err(Error::InvalidProgram);
            }
            if matches!(value, Value::Bytes(bytes) if bytes.len() > limits.string_bytes) {
                return Err(Error::ResourceLimit);
            }
        }
    }
    Ok(())
}

pub(super) fn omitted<'a>(formal_count: usize, receiver_offset: usize,
    supplied_count: usize, defaults: &'a [Value]) -> Result<&'a [Value], Error> {
    let required = required_end(formal_count, receiver_offset, defaults)?;
    if supplied_count < required || supplied_count > formal_count { return Err(Error::ArgumentCount); }
    defaults.get(supplied_count - required..).ok_or(Error::InvalidProgram)
}

/// A missing optional formal is represented by None; the caller then takes
/// its immutable default from the resolved body's own metadata.
pub(super) fn default_at(formal_count: usize, receiver_offset: usize,
    slot: usize, defaults: &[Value]) -> Result<&Value, Error> {
    let required = required_end(formal_count, receiver_offset, defaults)?;
    let index = slot.checked_sub(required).ok_or(Error::ArgumentCount)?;
    defaults.get(index).ok_or(Error::ArgumentCount)
}

/// Formal positions and extra arguments are disjoint, bounded by MAX_ARGS.
/// The extra positions retain caller order; their keys are not formal names.
pub(super) struct Binding {
    pub fixed: [Option<usize>; MAX_ARGS],
    pub extra_mask: u32,
}

/// PHP integer keys are positional regardless of their numeric value; byte
/// keys name fixed parameters exactly or go into the final variadic table.
/// Never name a receiver slot or allow a positional argument after a named one.
pub(super) fn bind(
    table: &PhpArray, formals: &[ByteString], receiver_offset: usize,
    formal_count: usize, defaults: &[Value], variadic: bool,
) -> Result<Binding, Error> {
    if formals.len() != formal_count || formal_count > MAX_ARGS { return Err(Error::InvalidProgram); }
    let fixed_count = formal_count.checked_sub(usize::from(variadic)).ok_or(Error::InvalidProgram)?;
    let required = required_end(fixed_count, receiver_offset, defaults)?;
    if table.len() > MAX_ARGS || (!variadic && table.len() > fixed_count - receiver_offset) {
        return Err(Error::ArgumentCount);
    }
    let mut binding = Binding { fixed: [None; MAX_ARGS], extra_mask: 0 };
    let mut positional = receiver_offset;
    let mut named_started = false;
    for origin in 0..table.len() {
        let (key, _) = table.entry(origin).ok_or(Error::InvalidProgram)?;
        let target = if let Some(name) = key.as_bytes() {
            named_started = true;
            (receiver_offset..fixed_count).find(|&i| formals[i].as_bytes() == name)
        } else {
            if named_started { return Err(Error::UnsupportedOperands); }
            if positional < fixed_count {
                let index = positional;
                positional += 1;
                Some(index)
            } else if variadic { None } else { return Err(Error::ArgumentCount); }
        };
        if let Some(target) = target {
            if binding.fixed[target].replace(origin).is_some() { return Err(Error::UnsupportedOperands); }
        } else if variadic {
            // Each input has one unique table position. Integer keys will be
            // appended with fresh indices; named keys retain their exact bytes.
            binding.extra_mask |= 1u32 << origin;
        } else { return Err(Error::UnsupportedOperands); }
    }
    if binding.fixed[receiver_offset..required].iter().any(Option::is_none) {
        return Err(Error::ArgumentCount);
    }
    Ok(binding)
}
