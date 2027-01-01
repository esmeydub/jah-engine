//! Enumerate the active declaration and variable tables for PHP reflection.
use super::*;

// Native classes implemented by the request runtime. The public spellings are
// also used by get_declared_classes() and get_declared_interfaces().
const CLASSES: &[&str] = &[
    "stdClass",
    "Closure",
    "Fiber",
    "PropertyHookType",
    "Generator",
    "WeakReference",
    "WeakMap",
    "SensitiveParameterValue",
    "Attribute",
    "Deprecated",
    "ReflectionClass",
    "ReflectionEnum",
    "ReflectionObject",
    "ReflectionMethod",
    "ReflectionProperty",
    "ReflectionType",
    "ReflectionNamedType",
    "ReflectionUnionType",
    "ReflectionIntersectionType",
    "ReflectionFunction",
    "ReflectionParameter",
    "ReflectionAttribute",
    "ReflectionClassConstant",
    "DateTime",
    "DateTimeImmutable",
    "DateTimeZone",
    "DatePeriod",
    "DateInterval",
    "Locale",
    "ArrayIterator",
    "ArrayObject",
    "EmptyIterator",
    "IteratorIterator",
    "MultipleIterator",
    "FilterIterator",
    "RecursiveDirectoryIterator",
    "RecursiveIteratorIterator",
    "SplFixedArray",
    "SplObjectStorage",
    "SplFileInfo",
    "InvalidArgumentException",
    "ReflectionException",
    "JsonException",
];
const INTERFACES: &[&str] = &[
    "Throwable",
    "Reflector",
    "UnitEnum",
    "BackedEnum",
    "DateTimeInterface",
    "ArrayAccess",
    "OuterIterator",
    "RecursiveIterator",
    "IteratorAggregate",
    "Iterator",
    "Traversable",
    "Countable",
    "Stringable",
    "JsonSerializable",
    "Serializable",
    "SplObserver",
    "SplSubject",
];

pub(super) fn builtin_parents(name: &str) -> &'static [&'static str] {
    match name {
        "weakmap" => &["ArrayAccess", "Countable", "IteratorAggregate"],
        "splobjectstorage" => &["ArrayAccess", "Countable", "Iterator"],
        "splfixedarray" => &["ArrayAccess", "Countable"],
        "arrayobject" => &["ArrayAccess", "Countable", "IteratorAggregate"],
        "datetime" | "datetimeimmutable" => &["DateTimeInterface"],
        "reflectionfunction" | "reflectionmethod" => &["ReflectionFunctionAbstract"],
        "reflectionobject" | "reflectionenum" => &["ReflectionClass"],
        "reflectionnamedtype" | "reflectionuniontype" | "reflectionintersectiontype" => &["ReflectionType"],
        "reflectionfunctionabstract" | "reflectionclass" | "reflectionproperty"
        | "reflectionparameter" | "reflectionclassconstant" => &["Reflector"],
        "reflector" | "throwable" => &["Stringable"],
        "jsonexception" => &["Exception"],
        "recursivedirectoryiterator" => &["Iterator", "RecursiveIterator"],
        "recursiveiterator" | "filteriterator" | "recursiveiteratoriterator" | "iteratoriterator"
        | "generator" | "arrayiterator" | "emptyiterator" | "multipleiterator" => &["Iterator"],
        "iterator" | "iteratoraggregate" => &["Traversable"],
        _ => &[],
    }
}

pub(super) fn builtin_class_spelling(name: &str) -> Option<&'static str> {
    CLASSES.iter().copied().find(|known| known.eq_ignore_ascii_case(name))
}

pub(super) fn builtin_class_kind(name: &str) -> Option<&'static str> {
    if INTERFACES
        .iter()
        .any(|known| known.eq_ignore_ascii_case(name))
    {
        Some("interface")
    } else if super::super::exceptions::ThrowableClass::named(name.as_bytes()).is_some()
        || builtin_class_spelling(name).is_some()
    {
        Some("class")
    } else {
        None
    }
}

impl Request {
    pub(super) fn lookup_declared_type(&self, name: &str) -> Option<&Class> {
        let name = name.to_ascii_lowercase();
        let id = self
            .aliases
            .get(&name)
            .map_or(name, |alias| alias.to_ascii_lowercase());
        self.classes.get(&id)
    }

    pub(super) fn declared_type_names(&self, kind: &str) -> R<V> {
        let mut array = self.array();
        let native = match kind {
            "class" => CLASSES,
            "interface" => INTERFACES,
            _ => &[],
        };
        for name in native {
            array
                .append(text(name)?)
                .map_err(|_| "native declaration count")?;
        }
        if kind == "class" {
            use super::super::exceptions::ThrowableClass;
            for throwable in ThrowableClass::BUILTINS {
                let name = throwable.name();
                if !name.eq_ignore_ascii_case("Throwable")
                    && !CLASSES
                        .iter()
                        .any(|known| known.eq_ignore_ascii_case(name))
                {
                    array
                        .append(text(name)?)
                        .map_err(|_| "native declaration count")?;
                }
            }
        }
        for (name, actual) in &self.declared_types {
            if actual == kind || kind == "class" && actual == "enum" {
                array
                    .append(text(name)?)
                    .map_err(|_| "user declaration count")?;
            }
        }
        Ok(V::Array(array))
    }

    pub(super) fn defined_variables(&mut self, frame: &Frame) -> R<V> {
        let mut array = self.array();
        if frame.ctx.function.is_empty() && frame.vars.contains_key("$argc") {
            for (key, value) in self.globals.ordered() {
                if let Some(key) = key.strip_prefix('$').filter(|key| *key != "GLOBALS") {
                    array
                        .set(Key::bytes(key.as_bytes()), value.share())
                        .map_err(|_| "global variable index")?;
                }
            }
        }
        for (key, value) in frame.vars.ordered() {
            if let Some(key) = key
                .strip_prefix('$')
                .filter(|key| !matches!(*key, "this" | "GLOBALS"))
            {
                array
                    .set(Key::bytes(key.as_bytes()), value.share())
                    .map_err(|_| "local variable index")?;
            }
        }
        self.work = self
            .work
            .checked_sub(array.len())
            .ok_or("variable inspection work")?;
        Ok(V::Array(array))
    }
}

const EXTENSIONS: &[&str] = &["Core", "date", "pcre", "standard", "SPL", "filter", "json", "tokenizer"];

pub(super) fn has_extension(name: &str) -> bool {
    EXTENSIONS.iter().any(|known| known.eq_ignore_ascii_case(name))
}

impl Request {
    pub(super) fn loaded_extensions(&self, zend: bool) -> R<V> {
        let mut extensions = self.array();
        if !zend {
            for name in EXTENSIONS {
                extensions.append(text(name)?).map_err(|_| "extension table size")?;
            }
        }
        Ok(V::Array(extensions))
    }

    pub(super) fn extension_functions(&self, name: &str) -> R<V> {
        let extension = if name.eq_ignore_ascii_case("zend") { "Core" } else { name };
        if !has_extension(extension) {
            return Ok(V::Bool(false));
        }
        let mut functions = self.array();
        for name in native_names().filter(|name| function_extension(name).eq_ignore_ascii_case(extension)) {
            functions.append(text(name)?).map_err(|_| "extension function count")?;
        }
        Ok(V::Array(functions))
    }

    pub(super) fn defined_functions(&self) -> R<V> {
        let mut user = self.array();
        let mut names = self.functions.iter().collect::<Vec<_>>();
        names.sort_unstable_by_key(|(name, function)| (function.ctx.source, function.ctx.declaration_line, *name));
        for (name, _) in names {
            user.append(text(name)?).map_err(|_| "function table size")?;
        }
        let mut internal = self.array();
        for name in native_names() {
            internal.append(text(name)?).map_err(|_| "function table size")?;
        }
        let mut result = self.array();
        result.set(Key::bytes(b"internal"), V::Array(internal)).map_err(|_| "function groups")?;
        result.set(Key::bytes(b"user"), V::Array(user)).map_err(|_| "function groups")?;
        Ok(V::Array(result))
    }

    pub(super) fn defined_constants(&mut self, grouped: bool) -> R<V> {
        let mut public = self.array();
        for name in CONSTANTS {
            if let Some(value) = self.constants.lookup(name.as_bytes(), DEFAULT_LIMITS).map_err(|_| "constant table size")? {
                public.set(Key::bytes(name.as_bytes()), value).map_err(|_| "constant table size")?;
            }
        }
        let mut user = self.array();
        for (name, value) in self.constants.entries() {
            let array = if grouped { &mut user } else { &mut public };
            array.set(Key::bytes(name.as_bytes()), value.share()).map_err(|_| "constant table size")?;
        }
        let mut declarations = self.declared.iter().collect::<Vec<_>>();
        declarations.sort_unstable_by_key(|(name, _)| *name);
        for (name, value) in declarations {
            let array = if grouped { &mut user } else { &mut public };
            array.set(Key::bytes(name.as_bytes()), value.share()).map_err(|_| "constant table size")?;
        }
        if !grouped {
            return Ok(V::Array(public));
        }
        let mut result = self.array();
        result.set(Key::bytes(b"Core"), V::Array(public)).map_err(|_| "constant groups")?;
        if !user.is_empty() {
            result.set(Key::bytes(b"user"), V::Array(user)).map_err(|_| "constant groups")?;
        }
        Ok(V::Array(result))
    }

    pub(super) fn declared_method_names(&mut self, frame: &Frame, subject: &V) -> R<V> {
        let mut class = self.object_class(subject)?;
        if !self.known(&class) && !self.link_pending_class(&class)? {
            self.autoload(&class)?;
        }
        let mut methods = self.array();
        let mut seen = HashSet::new();
        while let Some(declaration) = self.lookup_declared_type(&class) {
            for key in &declaration.method_order {
                let Some(method) = declaration.methods.get(key).or_else(|| declaration.signatures.get(key)) else { continue };
                if !seen.insert(key.clone()) {
                    continue;
                }
                let owner = &method.ctx.class;
                let caller = &frame.ctx.class;
                let permitted = match method.visibility.as_str() {
                    "private" => caller.eq_ignore_ascii_case(owner),
                    "protected" => !caller.is_empty() && (self.is_a(caller, owner) || self.is_a(owner, caller)),
                    _ => true,
                };
                if permitted {
                    methods.append(text(method.ctx.exposed_function_name())?).map_err(|_| "method table size")?;
                }
            }
            class = declaration.base.clone();
        }
        Ok(V::Array(methods))
    }

    pub(super) fn native_math(&mut self, frame: &Frame, name: &str, value: &V, line: Option<u32>) -> R<V> {
        let number = if let V::Float(value) = value {
            *value
        } else if let V::Int(value) = value {
            *value as f64
        } else if !self.call_trace.scope_strict(&frame.ctx) {
            if matches!(value, V::Null) {
                self.unit_deprecation_at(frame, line, &format!(
                    "{name}(): Passing null to parameter #1 ($num) of type float is deprecated",
                ))?;
            }
            super::super::arithmetic_coercion::number(value, OUTPUT_LIMIT)
                .map(super::super::Number::float)
                .map_err(|_| "math argument conversion")?
        } else {
            let kind = self.value_type(value)?;
            return self.native_exception("TypeError", format!("{name}(): Argument #1 ($num) must be of type float, {kind} given"));
        };
        Ok(match name {
            "cos" => V::Float(number.cos()),
            "sin" => V::Float(number.sin()),
            "is_nan" => V::Bool(number.is_nan()),
            "is_infinite" => V::Bool(number.is_infinite()),
            "is_finite" => V::Bool(number.is_finite()),
            _ => return Err("unknown mathematical function".into()),
        })
    }
}

fn native_names() -> impl Iterator<Item = &'static str> {
    super::native_functions::NAMES.iter().copied().chain(
        super::super::Sequence::entries().iter()
            .filter(|(_, op)| !op.mutates())
            .filter_map(|(name, _)| std::str::from_utf8(name).ok())
            .filter(|name| !super::native_functions::contains(name)),
    )
}

fn function_extension(name: &str) -> &'static str {
    match name {
        "get_declared_classes" | "get_declared_interfaces" | "get_declared_traits" | "get_defined_functions" |
        "get_defined_constants" | "get_class_methods" | "class_exists" | "interface_exists" | "trait_exists" |
        "function_exists" | "get_class" | "get_parent_class" | "get_called_class" | "method_exists" |
        "property_exists" | "define" | "defined" | "constant" | "get_defined_vars" => "Core",
        "date" | "gmdate" => "date",
        "token_get_all" => "tokenizer",
        "json_encode" | "json_decode" | "json_last_error" | "json_last_error_msg" => "json",
        "spl_autoload_register" | "spl_autoload_unregister" | "spl_autoload_functions" |
        "iterator_to_array" | "iterator_count" => "SPL",
        name if name.starts_with("preg_") => "pcre",
        _ => "standard",
    }
}

const CONSTANTS: &[&str] = &[
    "true", "false", "null", "INF", "NAN", "M_PI", "PHP_FLOAT_MAX", "PHP_FLOAT_MIN",
    "PHP_FLOAT_EPSILON", "PHP_FLOAT_DIG", "DEBUG_BACKTRACE_IGNORE_ARGS", "DEBUG_BACKTRACE_PROVIDE_OBJECT",
    "PHP_INT_MIN", "PHP_INT_MAX", "PHP_INT_SIZE", "SEEK_SET", "SEEK_CUR", "SEEK_END", "INI_USER", "INI_PERDIR", "INI_SYSTEM", "INI_ALL",
    "PHP_EOL", "PHP_SAPI", "PHP_VERSION", "PHP_EXTRA_VERSION", "DIRECTORY_SEPARATOR", "PATH_SEPARATOR",
    "PHP_VERSION_ID", "PHP_MAJOR_VERSION", "PHP_MINOR_VERSION", "PHP_RELEASE_VERSION",
    "E_ERROR", "E_WARNING", "E_PARSE", "E_NOTICE", "E_CORE_ERROR", "E_CORE_WARNING", "E_COMPILE_ERROR",
    "E_COMPILE_WARNING", "E_USER_ERROR", "E_USER_WARNING", "E_USER_NOTICE", "E_STRICT", "E_RECOVERABLE_ERROR",
    "E_DEPRECATED", "E_USER_DEPRECATED", "E_ALL",
];
