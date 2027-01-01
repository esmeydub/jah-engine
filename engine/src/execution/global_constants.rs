//! Request-local global constants. Entries own a COW snapshot without heap identities.
//! Admission counts logical payload bytes and work, not allocator capacity or RSS.
use super::{classes, scalar_cast, trace, ByteString, CastKind, Error, Function, Instruction as I, Limits, Value};

pub(super) const MAX_ENTRIES: usize = 1024;
pub(super) const STORAGE_LIMIT: usize = 1024 * 1024;
pub(super) const TOTAL_WORK: usize = 16 * 1024 * 1024;
const METADATA_LIMIT: usize = 1024 * 1024;
const ENTRY_COST: usize = 64;
const VALUE_COST: usize = 32;
const ARRAY_ENTRY_COST: usize = 32;

fn add(left: usize, right: usize) -> Result<usize, Error> {
    left.checked_add(right).ok_or(Error::ResourceLimit)
}
fn charge(remaining: &mut usize, amount: usize) -> Result<(), Error> {
    *remaining = remaining.checked_sub(amount).ok_or(Error::ResourceLimit)?;
    Ok(())
}

pub(super) fn static_name(name: &ByteString, limits: Limits) -> Result<(), Error> {
    if name.len() > classes::MAX_CLASS_NAME || name.len() > limits.string_bytes {
        return Err(Error::ResourceLimit);
    }
    if !classes::qualified_identifier(name.as_bytes()) { return Err(Error::InvalidProgram); }
    Ok(())
}

/// Check every new opcode, including uncalled bodies and unreachable code.
/// A source site is required even when diagnostics are currently disabled.
pub(super) fn validate_module(
    main: &[I], functions: &[Function], source: Option<trace::Source<'_>>, limits: Limits,
) -> Result<(), Error> {
    let mut metadata = METADATA_LIMIT;
    for (body, code) in std::iter::once((None, main))
        .chain(functions.iter().enumerate().map(|(index, function)| (Some(index), function.code.as_slice()))) {
        for (pc, instruction) in code.iter().enumerate() {
            let cost = match instruction {
                I::DeclareGlobalConstant { name, .. } => {
                    if body.is_some() { return Err(Error::InvalidProgram); }
                    static_name(name, limits)?;
                    add(32, name.len())?
                }
                I::ReadGlobalConstant { name, fallback, .. } => {
                    static_name(name, limits)?;
                    if let Some(fallback) = fallback {
                        static_name(fallback, limits)?;
                        if !classes::identifier(fallback.as_bytes())
                            || !name.as_bytes().contains(&b'\\')
                            || name.as_bytes().rsplit(|&b| b == b'\\').next() != Some(fallback.as_bytes()) {
                            return Err(Error::InvalidProgram);
                        }
                    }
                    add(add(32, name.len())?, fallback.as_ref().map_or(0, ByteString::len))?
                }
                I::DefineGlobalConstant { .. } | I::LookupGlobalConstant { .. } => 32,
                _ => continue,
            };
            charge(&mut metadata, cost)?;
            let source = source.ok_or(Error::InvalidProgram)?;
            if trace::site(source.layout, body, pc).is_none_or(|site| site.line == 0) {
                return Err(Error::InvalidProgram);
            }
        }
    }
    Ok(())
}

struct Entry {
    name: ByteString,
    prefix: usize,
    value: Value,
}

enum Builtin { Value(Value), Text(&'static [u8]) }
// Compatibility target shared by direct reads, defined() and constant().
pub(crate) fn version_number(name: &[u8]) -> Option<i64> {
    match name {
        b"PHP_VERSION_ID" => Some(80427),
        b"PHP_MAJOR_VERSION" => Some(8),
        b"PHP_MINOR_VERSION" => Some(4),
        b"PHP_RELEASE_VERSION" => Some(27),
        _ => None,
    }
}
fn builtin(name: &[u8]) -> Option<Builtin> {
    let value = if name.eq_ignore_ascii_case(b"true") { Value::Bool(true) }
        else if name.eq_ignore_ascii_case(b"false") { Value::Bool(false) }
        else if name.eq_ignore_ascii_case(b"null") { Value::Null }
        else {
            let integer = match name {
                b"INF"=>return Some(Builtin::Value(Value::Float(f64::INFINITY))),
                b"NAN"=>return Some(Builtin::Value(Value::Float(f64::NAN))),
                b"M_PI"=>return Some(Builtin::Value(Value::Float(std::f64::consts::PI))),
                b"PHP_FLOAT_MAX"=>return Some(Builtin::Value(Value::Float(f64::MAX))),
                b"PHP_FLOAT_MIN"=>return Some(Builtin::Value(Value::Float(f64::MIN_POSITIVE))),
                b"PHP_FLOAT_EPSILON"=>return Some(Builtin::Value(Value::Float(f64::EPSILON))),
                b"PHP_FLOAT_DIG"=>i64::from(f64::DIGITS),
                b"DEBUG_BACKTRACE_IGNORE_ARGS"=>2,
                b"DEBUG_BACKTRACE_PROVIDE_OBJECT"=>1,
                b"PHP_INT_MIN" => i64::MIN,
                b"PHP_INT_MAX" => i64::MAX,
                b"PHP_INT_SIZE" => i64::BITS as i64 / 8,
                b"SEEK_SET" => 0,
                b"SEEK_CUR" => 1,
                b"SEEK_END" => 2,
                b"INI_USER" => 1,
                b"INI_PERDIR" => 2,
                b"INI_SYSTEM" => 4,
                b"INI_ALL" => 7,
                b"E_STRICT" => 2048,
                b"ARRAY_FILTER_USE_BOTH" => 1,
                b"ARRAY_FILTER_USE_KEY" => 2,
                b"PHP_EOL" => return Some(Builtin::Text(b"\n")),
                b"PHP_SAPI" => return Some(Builtin::Text(b"cli")),
                b"PHP_VERSION" => return Some(Builtin::Text(b"8.4.27")),
                b"PHP_EXTRA_VERSION" => return Some(Builtin::Text(b"")),
                b"DIRECTORY_SEPARATOR" => return Some(Builtin::Text(b"/")),
                b"PATH_SEPARATOR" => return Some(Builtin::Text(b":")),
                key if version_number(key).is_some() => version_number(key)?,
                _ => i64::from(crate::ini::Settings::error_constant(name)?),
            };
            Value::Int(integer)
        };
    Some(Builtin::Value(value))
}

pub(super) struct Registry {
    entries: Vec<Entry>,
    storage: usize,
    remaining: usize,
}
impl Registry {
    pub(super) fn entries(&self) -> impl Iterator<Item = (&ByteString, &Value)> {
        self.entries.iter().map(|entry| (&entry.name, &entry.value))
    }

    pub(super) fn new() -> Self {
        Self { entries: Vec::new(), storage: 0, remaining: TOTAL_WORK }
    }

    /// Coercion uses the existing scalar formatter. No array or object coercion.
    pub(super) fn argument_name(&mut self, value: &Value, limits: Limits) -> Result<ByteString, Error> {
        if !super::scalar(value) { return Err(Error::UnsupportedValue); }
        match scalar_cast::apply(CastKind::String, value, limits.string_bytes, &mut self.remaining)? {
            Value::Bytes(bytes) => Ok(bytes),
            _ => Err(Error::InvalidProgram),
        }
    }

    fn prepare_name(&mut self, name: &[u8], limits: Limits) -> Result<usize, Error> {
        if name.len() > limits.string_bytes { return Err(Error::ResourceLimit); }
        charge(&mut self.remaining, add(name.len(), 1)?)?;
        Ok(name.iter().rposition(|&b| b == b'\\').map_or(0, |index| index + 1))
    }

    fn find(&mut self, name: &[u8], prefix: usize) -> Result<Option<usize>, Error> {
        for (index, entry) in self.entries.iter().enumerate() {
            // Bound comparisons even when lengths differ; no hidden unmetered scan.
            charge(&mut self.remaining, add(name.len().max(entry.name.len()), 1)?)?;
            let other = entry.name.as_bytes();
            if prefix == entry.prefix && other.len() == name.len()
                && other[..prefix].eq_ignore_ascii_case(&name[..prefix])
                && other[prefix..] == name[prefix..] {
                return Ok(Some(index));
            }
        }
        Ok(None)
    }

    pub(super) fn lookup(&mut self, name: &[u8], limits: Limits) -> Result<Option<Value>, Error> {
        let prefix = self.prepare_name(name, limits)?;
        if let Some(value) = builtin(name) {
            charge(&mut self.remaining, 2)?;
            return Ok(Some(match value {
                Builtin::Value(value) => value,
                Builtin::Text(text) => Value::Bytes(ByteString::from_bytes(text, limits.string_bytes)?),
            }));
        }
        let Some(index) = self.find(name, prefix)? else { return Ok(None); };
        charge(&mut self.remaining, 1)?;
        // Validated immutable payloads contain no identity edges and require no GC roots.
        Ok(Some(self.entries[index].value.share()))
    }

    pub(super) fn contains(&mut self, name: &[u8], limits: Limits) -> Result<bool, Error> {
        let prefix = self.prepare_name(name, limits)?;
        if builtin(name).is_some() { return Ok(true); }
        Ok(self.find(name, prefix)?.is_some())
    }

    pub(super) fn insert(&mut self, name: &ByteString, value: &Value, limits: Limits) -> Result<bool, Error> {
        let prefix = self.prepare_name(name.as_bytes(), limits)?;
        let value_cost = payload_cost(value, limits, 0, &mut self.remaining)?;
        if builtin(name.as_bytes()).is_some() || self.find(name.as_bytes(), prefix)?.is_some() {
            return Ok(false);
        }
        if self.entries.len() == MAX_ENTRIES { return Err(Error::ResourceLimit); }
        let cost = add(add(ENTRY_COST, name.len())?, value_cost)?;
        let next = add(self.storage, cost)?;
        if next > STORAGE_LIMIT { return Err(Error::ResourceLimit); }
        charge(&mut self.remaining, add(name.len(), 1)?)?;
        crate::memory::reserve(&mut self.entries, 1, MAX_ENTRIES)?;
        self.entries.push(Entry { name: name.share(), prefix, value: value.share() });
        self.storage = next;
        Ok(true)
    }

    pub(super) fn message(&mut self, parts: &[&[u8]], limits: Limits) -> Result<ByteString, Error> {
        let len = parts.iter().try_fold(0usize, |len, part| add(len, part.len()))?;
        if len > limits.string_bytes { return Err(Error::ResourceLimit); }
        charge(&mut self.remaining, add(len, 1)?)?;
        Ok(ByteString::from_slices(parts, limits.string_bytes, limits.string_bytes)?)
    }

    pub(super) fn undefined_message(&mut self, name: &[u8], limits: Limits) -> Result<ByteString, Error> {
        self.message(&[b"Undefined constant \"", name, b"\""], limits)
    }
}

fn payload_cost(value: &Value, limits: Limits, depth: usize, remaining: &mut usize) -> Result<usize, Error> {
    charge(remaining, VALUE_COST)?;
    let mut cost = VALUE_COST;
    match value {
        Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) => {}
        Value::Bytes(bytes) => {
            if bytes.len() > limits.string_bytes { return Err(Error::ResourceLimit); }
            charge(remaining, bytes.len())?;
            cost = add(cost, bytes.len())?;
        }
        Value::Array(array) => {
            if array.has_identity_edges() { return Err(Error::UnsupportedValue); }
            if depth >= crate::array::MAX_ARRAY_DEPTH { return Err(Error::ResourceLimit); }
            for index in 0..array.len() {
                charge(remaining, ARRAY_ENTRY_COST)?;
                let (key, child) = array.entry(index).ok_or(Error::InvalidProgram)?;
                let bytes = key.as_bytes().map_or(0, <[u8]>::len);
                if bytes > limits.string_bytes { return Err(Error::ResourceLimit); }
                charge(remaining, bytes)?;
                cost = add(cost, add(ARRAY_ENTRY_COST, bytes)?)?;
                cost = add(cost, payload_cost(child, limits, depth + 1, remaining)?)?;
                if cost > STORAGE_LIMIT { return Err(Error::ResourceLimit); }
            }
        }
        Value::Undefined | Value::Object(_) | Value::Reference(_) => return Err(Error::UnsupportedValue),
    }
    if cost > STORAGE_LIMIT { return Err(Error::ResourceLimit); }
    Ok(cost)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ArrayKey, PhpArray};
    fn limits() -> Limits { Limits { slots: 8, instructions: 64, steps: 64, string_bytes: STORAGE_LIMIT } }
    fn text(bytes: &[u8]) -> ByteString { ByteString::from_bytes(bytes, STORAGE_LIMIT).unwrap() }
    fn integer(value: Option<Value>) -> i64 { let Some(Value::Int(value)) = value else { panic!("expected integer") }; value }

    #[test]
    fn namespace_prefix_leaf_binary_names_and_request_isolation() {
        let mut registry = Registry::new();
        assert!(registry.insert(&text(b"Upper\\Inner\\Leaf"), &Value::Int(7), limits()).unwrap());
        assert_eq!(integer(registry.lookup(b"upper\\INNER\\Leaf", limits()).unwrap()), 7);
        assert!(registry.lookup(b"upper\\inner\\leaf", limits()).unwrap().is_none());
        assert!(registry.insert(&text(b"binary\0tail"), &Value::Int(9), limits()).unwrap());
        assert_eq!(integer(registry.lookup(b"binary\0tail", limits()).unwrap()), 9);
        assert!(registry.lookup(b"binary", limits()).unwrap().is_none());
        assert!(Registry::new().lookup(b"Upper\\Inner\\Leaf", limits()).unwrap().is_none());
    }

    #[test]
    fn builtin_and_duplicate_entries_keep_original_values() {
        let mut registry = Registry::new();
        assert!(!registry.insert(&text(b"TRUE"), &Value::Int(9), limits()).unwrap());
        assert!(matches!(registry.lookup(b"true", limits()).unwrap(), Some(Value::Bool(true))));
        assert!(registry.contains(b"NULL", limits()).unwrap());
        assert_eq!(integer(registry.lookup(b"INI_ALL", limits()).unwrap()), 7);
        assert!(registry.insert(&text(b"X"), &Value::Null, limits()).unwrap());
        assert!(!registry.insert(&text(b"X"), &Value::Int(2), limits()).unwrap());
        assert!(matches!(registry.lookup(b"X", limits()).unwrap(), Some(Value::Null)));
    }

    #[test]
    fn nested_arrays_have_independent_cow_owners_on_input_and_output() {
        let mut inner = PhpArray::new(8);
        inner.append(Value::Bytes(text(b"original"))).unwrap();
        let mut input = PhpArray::new(8);
        input.append(Value::Array(inner)).unwrap();
        let mut registry = Registry::new();
        registry.insert(&text(b"DATA"), &Value::Array(input.share()), limits()).unwrap();
        input.set(ArrayKey::int(0), Value::Int(100)).unwrap();
        let Some(Value::Array(mut output)) = registry.lookup(b"DATA", limits()).unwrap() else { panic!() };
        let Value::Array(child) = output.get(&ArrayKey::int(0)).unwrap() else { panic!() };
        let mut child = child.share();
        child.set(ArrayKey::int(0), Value::Bytes(text(b"changed"))).unwrap();
        output.set(ArrayKey::int(0), Value::Array(child)).unwrap();
        let Some(Value::Array(stored)) = registry.lookup(b"DATA", limits()).unwrap() else { panic!() };
        let Value::Array(child) = stored.get(&ArrayKey::int(0)).unwrap() else { panic!() };
        let Value::Bytes(bytes) = child.get(&ArrayKey::int(0)).unwrap() else { panic!() };
        assert_eq!(bytes.as_bytes(), b"original");
    }

    #[test]
    fn entry_and_storage_limits_fail_before_publishing() {
        let mut registry = Registry::new();
        for index in 0..MAX_ENTRIES {
            let name = text(format!("C{index:04}").as_bytes());
            assert!(registry.insert(&name, &Value::Int(1), limits()).unwrap());
        }
        assert_eq!(registry.insert(&text(b"OVER"), &Value::Int(2), limits()), Err(Error::ResourceLimit));
        assert_eq!(registry.entries.len(), MAX_ENTRIES);
        assert!(!registry.contains(b"OVER", limits()).unwrap());
        let mut registry = Registry::new();
        let large = Value::Bytes(text(&vec![b'x'; STORAGE_LIMIT / 2]));
        registry.insert(&text(b"FIRST"), &large, limits()).unwrap();
        let storage = registry.storage;
        assert_eq!(registry.insert(&text(b"SECOND"), &large, limits()), Err(Error::ResourceLimit));
        assert_eq!(registry.storage, storage);
        assert_eq!(registry.entries.len(), 1);
        assert!(!registry.contains(b"SECOND", limits()).unwrap());
    }

    #[test]
    fn cumulative_work_is_checked_before_copy_or_publication() {
        let mut registry = Registry::new();
        registry.remaining = 2;
        assert_eq!(registry.insert(&text(b"A"), &Value::Int(1), limits()), Err(Error::ResourceLimit));
        assert!(registry.entries.is_empty());
        let mut registry = Registry::new();
        registry.insert(&text(b"A"), &Value::Int(1), limits()).unwrap();
        registry.remaining = 1;
        assert!(matches!(registry.lookup(b"A", limits()), Err(Error::ResourceLimit)));
        assert_eq!(registry.entries.len(), 1);
        assert_eq!(registry.storage, ENTRY_COST + 1 + VALUE_COST);
    }

    #[test]
    fn raw_ir_rejects_every_global_opcode_even_when_unreachable_or_uncalled() {
        use super::super::{execute_capturing_output, ArrayMode};
        fn operations() -> Vec<I> { vec![
            I::DeclareGlobalConstant { name: text(b"A"), src: 0 },
            I::ReadGlobalConstant { dst: 0, name: text(b"A"), fallback: None },
            I::DefineGlobalConstant { dst: 0, name: 0, value: 0, case_insensitive: None },
            I::LookupGlobalConstant { dst: 0, name: 0, defined: true },
        ] }
        for instruction in operations() {
            let code = vec![I::Const { dst: 0, value: Value::Int(1) }, I::Emit { src: 0 }, I::Return { src: 0 }, instruction];
            let outcome = execute_capturing_output(&code, 1, &[], &[], limits(), 1024, ArrayMode::Contiguous);
            assert!(matches!(outcome.result, Err(Error::InvalidProgram)));
            assert!(outcome.output.is_empty());
        }
        for instruction in operations() {
            let main = [I::Const { dst: 0, value: Value::Int(1) }, I::Emit { src: 0 }, I::Return { src: 0 }];
            let function = Function { code: vec![instruction, I::Return { src: 0 }], slots: 1, params: 0, ref_mask: 0 };
            let outcome = execute_capturing_output(&main, 1, &[function], &[], limits(), 1024, ArrayMode::Segmented);
            assert!(matches!(outcome.result, Err(Error::InvalidProgram)));
            assert!(outcome.output.is_empty());
        }
    }

    #[test]
    fn static_metadata_requires_bounded_names_correct_fallback_and_source_sites() {
        let layout = trace::Layout {internal_class:false,strict_types:false,generators:Vec::new(),anonymous:Vec::new(),enum_mask:0,hook_names:Vec::new(), main: vec![trace::Site { direct:false,quiet_undefined_receiver:false,called_class:None,pc: 0, line: 1, supplied: 0 }],
            bodies: Vec::new(), classes: Vec::new(), variables: Vec::new(),
            authority: super::super::class_authority::Authority::empty() };
        let source = trace::Source { layout: &layout, file: b"x.php", php_fatal: true, settings: None };
        let valid = [I::ReadGlobalConstant { dst: 0, name: text(b"Ns\\A"), fallback: Some(text(b"A")) }];
        assert!(validate_module(&valid, &[], Some(source), limits()).is_ok());
        let invalid = [I::ReadGlobalConstant { dst: 0, name: text(b"Ns\\A"), fallback: Some(text(b"B")) }];
        assert_eq!(validate_module(&invalid, &[], Some(source), limits()), Err(Error::InvalidProgram));
        let no_site = [I::Const { dst: 0, value: Value::Null }, I::ReadGlobalConstant { dst: 0, name: text(b"A"), fallback: None }];
        assert_eq!(validate_module(&no_site, &[], Some(source), limits()), Err(Error::InvalidProgram));
        assert_eq!(static_name(&text(&[b'A'; 129]), limits()), Err(Error::ResourceLimit));
        assert_eq!(static_name(&text(b"Ns\\"), limits()), Err(Error::InvalidProgram));
    }
}
