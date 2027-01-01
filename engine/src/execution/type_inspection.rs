//! Native type introspection over borrowed, already dereferenced PHP values.
//! No coercion, traversal of an array, or copy of its payload is necessary.
use super::{numeric_string, string_operation_work, ByteString, Error, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeOperation {
    IsNull, IsBool, IsInt, IsFloat, IsString, IsArray, IsObject, IsScalar,
    IsNumeric, IsIterable, IsCountable, IsCallable, MethodExists, ClassExists, InterfaceExists, FunctionExists, GetType, GetDebugType,
    Sin, Cos, Tan, Degrees, Sqrt, Floor, Ceil, Ln, Log10, Upper, Lower, ToString, ClassMethods, ClassVars, Values, Keys, ClassOf, CurrentKey, FirstKey, LastKey, FirstValue, ArrayKeyExists, ArrayIsList, PropertyExists, StrContains, StrStartsWith, StrEndsWith, IsNan, IsFinite, IsInfinite, Chr, Ord,
}

impl TypeOperation {
    pub(crate) fn named(name: &[u8]) -> Option<Self> {
        const NAMES: &[(&[u8], TypeOperation)] = &[
            (b"is_null", TypeOperation::IsNull),
            (b"is_bool", TypeOperation::IsBool),
            (b"is_int", TypeOperation::IsInt),
            (b"is_integer", TypeOperation::IsInt),
            (b"is_long", TypeOperation::IsInt),
            (b"is_float", TypeOperation::IsFloat),
            (b"is_double", TypeOperation::IsFloat),
            (b"is_string", TypeOperation::IsString),
            (b"is_array", TypeOperation::IsArray),
            (b"is_object", TypeOperation::IsObject),
            (b"is_scalar", TypeOperation::IsScalar),
            (b"is_numeric", TypeOperation::IsNumeric),
            (b"is_iterable", TypeOperation::IsIterable),
            (b"is_countable", TypeOperation::IsCountable),
            (b"sin",TypeOperation::Sin),
            (b"cos",TypeOperation::Cos),
            (b"tan",TypeOperation::Tan),
            (b"deg2rad",TypeOperation::Degrees),
            (b"sqrt",TypeOperation::Sqrt),
            (b"floor",TypeOperation::Floor),
            (b"ceil",TypeOperation::Ceil),
            (b"log",TypeOperation::Ln),
            (b"log10",TypeOperation::Log10),
            (b"strtoupper",TypeOperation::Upper),
            (b"strtolower",TypeOperation::Lower),
            (b"strval",TypeOperation::ToString),
            (b"get_class_methods",TypeOperation::ClassMethods),
            (b"get_class_vars",TypeOperation::ClassVars),
            (b"array_values",TypeOperation::Values),
            (b"array_keys",TypeOperation::Keys),
            (b"array_key_first",TypeOperation::FirstKey),
            (b"array_key_last",TypeOperation::LastKey),
            (b"current",TypeOperation::FirstValue),
            (b"reset",TypeOperation::FirstValue),
            (b"key",TypeOperation::CurrentKey),
            (b"array_key_exists", TypeOperation::ArrayKeyExists),
            (b"array_is_list", TypeOperation::ArrayIsList),
            (b"property_exists", TypeOperation::PropertyExists),
            (b"str_contains", TypeOperation::StrContains),
            (b"str_starts_with", TypeOperation::StrStartsWith),
            (b"str_ends_with", TypeOperation::StrEndsWith),
            (b"is_nan", TypeOperation::IsNan),
            (b"is_finite", TypeOperation::IsFinite),
            (b"is_infinite", TypeOperation::IsInfinite),
            (b"chr", TypeOperation::Chr),
            (b"ord", TypeOperation::Ord),
            (b"is_callable", TypeOperation::IsCallable),
            (b"method_exists", TypeOperation::MethodExists),
            (b"class_exists", TypeOperation::ClassExists),
            (b"interface_exists", TypeOperation::InterfaceExists),
            (b"function_exists", TypeOperation::FunctionExists),
            (b"gettype", TypeOperation::GetType),
            (b"get_debug_type", TypeOperation::GetDebugType),
        ];
        NAMES.iter().find(|(candidate, _)| candidate.eq_ignore_ascii_case(name)).map(|(_, op)| *op)
    }

    pub(crate) fn returns_bytes(self) -> bool {
        matches!(self, Self::Upper|Self::Lower|Self::ToString|Self::GetType | Self::GetDebugType | Self::Chr)
    }
}

pub(super) fn evaluate(
    op: TypeOperation, value: &Value, limit: usize,
    numeric_remaining: &mut usize, output_remaining: &mut usize,
) -> Result<Value, Error> {
    use TypeOperation::*;
    if matches!(value, Value::Undefined | Value::Reference(_)) {
        return Err(Error::InvalidProgram);
    }
    let result = match op {
        IsNull => matches!(value, Value::Null),
        IsBool => matches!(value, Value::Bool(_)),
        IsInt => matches!(value, Value::Int(_)),
        IsFloat => matches!(value, Value::Float(_)),
        IsString => matches!(value, Value::Bytes(_)),
        IsArray => matches!(value, Value::Array(_)),
        IsObject => matches!(value, Value::Object(_)),
        IsScalar => matches!(value, Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::Bytes(_)),
        IsIterable | IsCountable => matches!(value, Value::Array(_)),
        ArrayIsList => {
            let Value::Array(array) = value else { return Err(Error::UnsupportedOperands); };
            // Logical key order, independent of the physical segmented representation.
            let cost = array.len().checked_add(1).ok_or(Error::ResourceLimit)?;
            *numeric_remaining = numeric_remaining.checked_sub(cost).ok_or(Error::ResourceLimit)?;
            (0..array.len()).all(|i| array.entry(i).is_some_and(|(key, _)| key.as_int() == i64::try_from(i).ok()))
        },
        ClassMethods|ClassVars|Values|Keys=>return Err(Error::UnsupportedOperands),
        Upper|Lower|ToString=>{
            let converted=super::scalar_cast::apply(super::CastKind::String,value,limit,output_remaining)?;
            if op==ToString{return Ok(converted)}
            let Value::Bytes(s)=converted else{return Err(Error::InvalidProgram)};
            let mut bytes=Vec::new();
            crate::memory::reserve(&mut bytes,s.len(),limit)?;
            bytes.extend_from_slice(s.as_bytes());
            if op==Upper{bytes.make_ascii_uppercase()}else{bytes.make_ascii_lowercase()}
            return Ok(Value::Bytes(ByteString::from_bytes(&bytes,limit)?))
        }
        Sin|Cos|Tan|Degrees|Sqrt|Floor|Ceil|Ln|Log10|IsNan | IsFinite | IsInfinite => {
            let number = match value {
                Value::Float(n) => *n,
                Value::Int(n) => *n as f64,
                Value::Bool(n) => if *n { 1.0 } else { 0.0 },
                Value::Null => 0.0,
                _ => return Err(Error::UnsupportedOperands),
            };
            match op {
                Sin=>return Ok(Value::Float(number.sin())),
                Cos=>return Ok(Value::Float(number.cos())),
                Tan=>return Ok(Value::Float(number.tan())),
                Degrees=>return Ok(Value::Float(number.to_radians())),
                Sqrt=>return Ok(Value::Float(number.sqrt())),
                Floor=>return Ok(Value::Float(number.floor())),
                Ceil=>return Ok(Value::Float(number.ceil())),
                Ln=>return Ok(Value::Float(number.ln())),
                Log10=>return Ok(Value::Float(number.log10())),
                IsNan => number.is_nan(), IsFinite => number.is_finite(), IsInfinite => number.is_infinite(), _ => unreachable!() }
        },
        Chr => {
            let byte = match value {
                Value::Int(n) => *n as u8,
                Value::Bool(n) => u8::from(*n),
                _ => return Err(Error::UnsupportedOperands),
            };
            let next = output_remaining.checked_sub(2).ok_or(Error::ResourceLimit)?;
            let result = ByteString::from_bytes(&[byte], limit)?;
            *output_remaining = next;
            return Ok(Value::Bytes(result));
        },
        Ord => {
            let Value::Bytes(bytes) = value else { return Err(Error::UnsupportedOperands); };
            return Ok(Value::Int(i64::from(bytes.as_bytes().first().copied().unwrap_or(0))));
        },
        // Declaration lookup is source-linked. The VM handles these branches;
        // the borrowed-value evaluator is deliberately unable to synthesize a
        // result without the module's validated declaration metadata.
        ClassExists | InterfaceExists | FunctionExists | IsCallable | MethodExists
        | ClassOf | CurrentKey | FirstKey | LastKey | FirstValue | ArrayKeyExists | PropertyExists | StrContains | StrStartsWith | StrEndsWith => return Err(Error::InvalidProgram),
        IsNumeric => match value {
            Value::Int(_) | Value::Float(_) => true,
            Value::Bytes(bytes) => {
                string_operation_work::unary(value, numeric_remaining)?;
                numeric_string::classify(bytes.as_bytes()).is_some()
            },
            _ => false,
        },
        GetType | GetDebugType => {
            let debug = op == GetDebugType;
            let name: &[u8] = match value {
                Value::Null => if debug { b"null" } else { b"NULL" },
                Value::Bool(_) => if debug { b"bool" } else { b"boolean" },
                Value::Int(_) => if debug { b"int" } else { b"integer" },
                Value::Float(_) => if debug { b"float" } else { b"double" },
                Value::Bytes(_) => b"string",
                Value::Array(_) => b"array",
                // Debug names for objects are resolved by the VM's existing
                // class metadata path, including throwable and stdClass names.
                Value::Object(_) if !debug => b"object",
                _ => return Err(Error::InvalidProgram),
            };
            let cost = name.len().checked_add(1).ok_or(Error::ResourceLimit)?;
            let next = output_remaining.checked_sub(cost).ok_or(Error::ResourceLimit)?;
            let result = ByteString::from_bytes(name, limit)?;
            *output_remaining = next;
            return Ok(Value::Bytes(result));
        },
    };
    Ok(Value::Bool(result))
}


/// Inspect only the already linked request-local declaration tables. No
/// autoload, callbacks, object creation or external PHP process is involved.
/// Class and function names are case-insensitive; namespace spelling remains
/// byte-exact except for one optional leading global separator.
pub(super) fn declaration_exists(
    op: TypeOperation, name: &[u8], classes: &[super::Class],
    source: Option<super::trace::Source<'_>>,
) -> Result<bool, Error> {
    let source = source.ok_or(Error::InvalidProgram)?;
    let name = name.strip_prefix(b"\\").unwrap_or(name);
    if name.is_empty() { return Ok(false); }
    let exists = match op {
        TypeOperation::ClassExists | TypeOperation::InterfaceExists => {
            let interface = op == TypeOperation::InterfaceExists;
            if interface {
                // Throwable is the built-in interface represented by this VM.
                if name.eq_ignore_ascii_case(b"Throwable") { return Ok(true); }
            } else if name.eq_ignore_ascii_case(b"stdClass")
                || super::ThrowableClass::named(name).is_some()
            {
                return Ok(true);
            }
            classes.iter().enumerate().any(|(i, class)| {
                class.name.as_bytes().eq_ignore_ascii_case(name)
                    && source.layout.authority.types.get(i).map_or(!interface,|info| {
                        (info.kind == super::class_authority::Kind::Interface) == interface
                    })
            })
        }
        TypeOperation::FunctionExists => {
            super::return_types::builtin_callable(name)
                || source.layout.bodies.iter().any(|body| {
                    body.class.is_none() && body.name.as_bytes().eq_ignore_ascii_case(name)
                })
        }
        _ => return Err(Error::InvalidProgram),
    };
    Ok(exists)
}

/// Inspect the request-local method declarations without invoking methods,
/// autoloading a class or manufacturing a receiver. The two operands are
/// captured in an ordinary PHP array by the compiler, with owned edges.
pub(super) fn lazy_reflection_method(class: &[u8], name: &[u8]) -> bool {
    (class.eq_ignore_ascii_case(b"ReflectionClass") || class.eq_ignore_ascii_case(b"ReflectionObject"))
        && [b"newLazyGhost".as_slice(), b"newLazyProxy", b"resetAsLazyGhost", b"resetAsLazyProxy",
            b"initializeLazyObject", b"isUninitializedLazyObject", b"markLazyObjectAsInitialized",
            b"getLazyInitializer"].iter().any(|method| method.eq_ignore_ascii_case(name))
}

pub(super) fn method_exists(
    input: &Value, heap: &crate::Heap, classes: &[super::Class],
    source: Option<super::trace::Source<'_>>, ancestors: &[u64],
) -> Result<bool, Error> {
    let linked = source.ok_or(Error::InvalidProgram)?;
    let Value::Array(values) = input else { return Err(Error::InvalidProgram); };
    if values.len() != 2 { return Err(Error::InvalidProgram); }
    let receiver = values.get(&super::ArrayKey::int(0)).ok_or(Error::InvalidProgram)?;
    let method = values.get(&super::ArrayKey::int(1)).ok_or(Error::InvalidProgram)?;
    let Value::Bytes(method) = heap.dereference(method)? else { return Err(Error::UnsupportedOperands); };
    let member = method.as_bytes();
    let closure_method = || [b"__invoke".as_slice(),b"bindTo",b"bind",b"call",b"fromCallable",b"__construct"].iter().any(|n|member.eq_ignore_ascii_case(n));
    let (class, class_name_only) = match heap.dereference(receiver)? {
        Value::Object(id) => {
            if heap.closure_function(*id)?.is_some(){return Ok(closure_method())}
            if let Some(data)=heap.throwable(*id)? {
                if member.eq_ignore_ascii_case(b"getSeverity"){return Ok(data.class()==super::ThrowableClass::ErrorException);}
                return Ok(super::classes::ThrowableMethod::named(member).is_some());
            }
            let tag = heap.object_class(*id)?;
            if tag == 0 { return Ok(false); }
            (usize::from(tag - 1), false)
        },
        Value::Bytes(class) => {
            let bytes = class.as_bytes().strip_prefix(b"\\").unwrap_or(class.as_bytes());
            if bytes.eq_ignore_ascii_case(b"Closure"){return Ok(closure_method());}
            if lazy_reflection_method(bytes, member) { return Ok(true); }
            if let Some(class)=super::ThrowableClass::named(bytes) {
                if member.eq_ignore_ascii_case(b"getSeverity"){return Ok(class==super::ThrowableClass::ErrorException);}
                return Ok(super::classes::ThrowableMethod::named(member).is_some());
            }
            let Some(index) = classes.iter().position(|entry| entry.name.as_bytes().eq_ignore_ascii_case(bytes))
                else { return Ok(false); };
            (index, true)
        },
        _ => return Err(Error::UnsupportedOperands),
    };
    let mask = *ancestors.get(class).ok_or(Error::InvalidProgram)?;
    for (index, body) in linked.layout.bodies.iter().enumerate() {
        let Some(owner) = body.class else { continue; };
        if owner >= classes.len() { return Err(Error::InvalidProgram); }
        if mask & (1u64 << owner) != 0 && body.name.as_bytes().eq_ignore_ascii_case(member) {
            if class_name_only && owner != class &&
                linked.layout.authority.method_visibility.get(index).copied()
                    == Some(super::class_authority::Visibility::Private) {
                continue;
            }
            return Ok(true);
        }
    }
    Ok(false)
}

/// Binary-safe, read-only native predicates over two source-ordered operands.
/// The compiler places operands into a regular two-element PHP array to retain
/// all object/reference owners through the call and a possible collection.
pub(super) fn paired_predicate(
    op: TypeOperation, input: &Value, heap: &crate::Heap, classes: &[super::Class],
    remaining: &mut usize,
) -> Result<bool, Error> {
    let Value::Array(values) = input else { return Err(Error::InvalidProgram); };
    if values.len() != 2 { return Err(Error::InvalidProgram); }
    let first = heap.dereference(values.get(&super::ArrayKey::int(0)).ok_or(Error::InvalidProgram)?)?;
    let second = heap.dereference(values.get(&super::ArrayKey::int(1)).ok_or(Error::InvalidProgram)?)?;
    match op {
        TypeOperation::ArrayKeyExists => {
            let Value::Array(array) = second else { return Err(Error::UnsupportedOperands); };
            let key = super::array_key(first)?;
            let cost = 1usize.checked_add(key.as_bytes().map_or(0, |b| b.len())).ok_or(Error::ResourceLimit)?;
            *remaining = remaining.checked_sub(cost).ok_or(Error::ResourceLimit)?;
            Ok(array.get(&key).is_some())
        },
        TypeOperation::PropertyExists => {
            let Value::Bytes(name) = second else { return Err(Error::UnsupportedOperands); };
            let name = name.as_bytes();
            let (class, object) = match first {
                Value::Object(id) => (heap.object_class(*id)?, Some(*id)),
                Value::Bytes(class) => {
                    let name = class.as_bytes().strip_prefix(b"\\").unwrap_or(class.as_bytes());
                    if name.eq_ignore_ascii_case(b"stdClass") { return Ok(false); }
                    let Some(index) = classes.iter().position(|c| c.name.as_bytes().eq_ignore_ascii_case(name))
                        else { return Ok(false); };
                    (super::classes::tag(index)?, None)
                },
                _ => return Err(Error::UnsupportedOperands),
            };
            if let Some(id) = object {
                let (_, fields) = heap.comparison_fields(id)?;
                if fields.iter().any(|(property, _)| property.as_bytes() == name) { return Ok(true); }
            }
            if class == 0 || super::ThrowableClass::from_tag(class).is_some() { return Ok(false); }
            let index = usize::from(class - 1);
            let declared = classes.get(index).ok_or(Error::InvalidProgram)?;
            let cost = (declared.properties.len() + 1).checked_mul(name.len().saturating_add(1))
                .ok_or(Error::ResourceLimit)?;
            *remaining = remaining.checked_sub(cost).ok_or(Error::ResourceLimit)?;
            Ok(declared.properties.iter().any(|(property, _)| property.as_bytes() == name))
        },
        TypeOperation::StrContains | TypeOperation::StrStartsWith | TypeOperation::StrEndsWith => {
            let (Value::Bytes(haystack), Value::Bytes(needle)) = (first, second) else {
                return Err(Error::UnsupportedOperands);
            };
            let cost = if op == TypeOperation::StrContains && !needle.is_empty() {
                haystack.len().checked_add(1).and_then(|len| len.checked_mul(needle.len()))
            } else { haystack.len().checked_add(needle.len()).and_then(|len| len.checked_add(1)) }
                .ok_or(Error::ResourceLimit)?;
            *remaining = remaining.checked_sub(cost).ok_or(Error::ResourceLimit)?;
            let haystack = haystack.as_bytes();
            let needle = needle.as_bytes();
            Ok(match op {
                TypeOperation::StrContains => needle.is_empty() || haystack.windows(needle.len()).any(|w| w == needle),
                TypeOperation::StrStartsWith => haystack.starts_with(needle),
                TypeOperation::StrEndsWith => haystack.ends_with(needle),
                _ => unreachable!(),
            })
        },
        _ => Err(Error::InvalidProgram),
    }
}

#[cfg(test)]
mod native_number_tests {
    use super::*;

    #[test]
    fn finite_nan_and_infinite_are_disjoint_and_nonmutating() {
        for (number, finite, nan, infinite) in [
            (f64::NAN, false, true, false),
            (f64::INFINITY, false, false, true),
            (f64::NEG_INFINITY, false, false, true),
            (0.0, true, false, false),
            (-0.0, true, false, false),
        ] {
            let value = Value::Float(number);
            for (op, expected) in [
                (TypeOperation::IsFinite, finite),
                (TypeOperation::IsNan, nan),
                (TypeOperation::IsInfinite, infinite),
            ] {
                let mut numeric = 100;
                let mut output = 100;
                let result = evaluate(op, &value, 100, &mut numeric, &mut output).unwrap();
                assert!(matches!(result, Value::Bool(actual) if actual == expected));
            }
        }
    }
}
