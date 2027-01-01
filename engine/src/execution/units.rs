//! Request-local execution for file sets whose require targets depend on
//! method calls, closures or control flow. Reuse the scanner, heap, COW
//! arrays, array writes, constants and operators of the bytecode VM.
use super::{global_constants::Registry, ArrayMode, Op};
use crate::compiler::{
    units::{decode, scan, Code, Item as T, Shared, Units},
    DEFAULT_LIMITS, OUTPUT_LIMIT, SOURCE_LIMIT,
};
use crate::{ArrayKey as Key, ByteString, Heap, ObjectId, PhpArray, Value as V};
use std::{
    cell::OnceCell,
    collections::{HashMap as Map, HashSet},
    io::Read,
    path::{Path, PathBuf},
    rc::Rc,
};
mod array_object;
mod object_iterator;
mod object_map_contracts;
mod object_map_store;
mod object_walk;
mod array_cursor;
mod anonymous_classes;
mod locale_settings;
mod ticks;
mod string_natives;
mod value_export;
mod coalesce_locations;
mod array_sort;
mod array_unique;
mod multisort;
mod multiple_iterator;
mod array_predicates;
mod array_callbacks;
mod array_construction;
mod arithmetic;
mod builtins;
mod calls;
mod method_scope;
mod shutdown;
mod casts;
mod call_arguments;
mod integer_update;
mod integer_expression;

const UNIT_DEPTH_LIMIT: usize = 192;
mod callback_contracts;
mod call_trace;
mod throwable_values;
mod sensitive_arguments;
mod closure_calls;
mod closure_identity;
mod closure_debug;
mod trampolines;
mod digest;
mod diagnostic_events;
mod dump_fields;
mod enums;
mod expr;
mod evaluation;
mod declarations;
mod deprecation;
mod unit_linking;
mod imports;
mod destructuring;
mod contracts;
mod generators;
mod gc_boundaries;
mod generator_expressions;
mod fibers;
mod fiber_calls;
mod fiber_arguments;
mod iteration;
mod introspection;
mod interpolation;
mod symbols;
mod increment;
mod json_values;
mod json_decode;
mod lazy_objects;
mod magic_properties;
mod native_arguments;
mod native_functions;

pub(crate) fn is_mutable_array_function(name: &[u8]) -> bool {
    std::str::from_utf8(name).is_ok_and(array_cursor::mutable_array_builtin)
}

pub(crate) fn is_request_function(name: &[u8]) -> bool {
    std::str::from_utf8(name).is_ok_and(native_functions::contains)
}
mod aliases;
mod assertions;
mod offsets;
mod control;
mod return_notice;
mod mano_amiga;
mod parametros;
mod call_types;
mod class_constants;
mod constant_validation;
mod pattern;
mod predictor;
mod optimization;
mod signals;
mod serialization;
mod tuning;
#[cfg(any(test, feature = "transformer-lab"))]
pub mod observation;
#[cfg(any(test, feature = "transformer-lab"))]
type LabMeasurement = observation::Measurement;
#[cfg(not(any(test, feature = "transformer-lab")))]
type LabMeasurement = ();
mod reflection;
mod reflection_hooks;
mod reflection_native;
mod reflection_export;
mod random_values;
mod reflection_types;
mod reflection_attributes;
mod property_metadata;
mod parent_hooks;
mod property_hooks;
mod hook_visibility;
mod hook_variance;
mod highlight_source;
mod promoted_properties;
mod property_types;
mod field_defaults;
mod frame_arguments;
mod property_references;
mod property_access;
mod property_write;
mod array_write_locations;
mod call_result_dimensions;
mod property_iteration;
mod variable_names;
mod version_comparison;
mod dynamic_constants;
mod unit_comparison;
mod spl;
mod streams;
mod user_streams;
mod static_links;
mod tipos;
mod trait_properties;
mod trait_methods;
mod tokens;
mod utc;
type R<A> = Result<A, String>;
type Vars = Map<String, V>;
type Tokens = [T];

fn s(t: &Tokens, i: usize) -> &str {
    t.get(i).map_or("", T::s)
}
fn at(t: &Tokens, i: usize) -> R<&T> {
    t.get(i).ok_or_else(|| "missing operand".into())
}
// Optional lookups are common during preparation. Only materialize the
// diagnostic when a caller actually propagates the missing token.
struct MissingToken(&'static str);
impl From<MissingToken> for String {
    fn from(token: MissingToken) -> Self {
        format!("expected {}", token.0)
    }
}
#[inline]
fn seek(t: &Tokens, target: &'static str) -> Result<usize, MissingToken> {
    t.iter()
        .position(|u| u.s() == target)
        .ok_or(MissingToken(target))
}
fn parts(t: &Tokens) -> impl Iterator<Item = &Tokens> {
    let mut pending_new = false;
    let mut class_header = false;
    t.split(move |token| {
        let word = token.s();
        if class_header {
            class_header = word != "{";
            return false;
        }
        if pending_new && word.eq_ignore_ascii_case("class") {
            class_header = true;
            pending_new = false;
            return false;
        }
        pending_new = word.eq_ignore_ascii_case("new")
            || (pending_new && (word == "[" || word.eq_ignore_ascii_case("readonly")));
        word == ","
    }).filter(|part| !part.is_empty())
}
fn spelling(t: &Tokens) -> String {
    t.iter().map(T::s).collect()
}
fn qualify(ns: &str, n: &str) -> String {
    let n = if n.get(..10).is_some_and(|prefix| prefix.eq_ignore_ascii_case("namespace\\")) {
        &n[10..]
    } else {
        n
    };
    if ns.is_empty() || n.starts_with('\\') {
        n.trim_start_matches('\\').to_owned()
    } else {
        format!("{ns}\\{n}")
    }
}
fn bytes(x: &str) -> R<ByteString> {
    ByteString::from_bytes(x.as_bytes(), OUTPUT_LIMIT).map_err(|_| "unit string limit".into())
}
fn text(x: &str) -> R<V> {
    Ok(V::Bytes(bytes(x)?))
}
fn string(v: &V) -> R<String> {
    match v {
        V::Bytes(b) => Ok(std::str::from_utf8(b.as_bytes())
            .map_err(|_| "string encoding")?
            .into()),
        V::Bool(true) => Ok("1".into()),
        V::Null | V::Bool(false) => Ok(String::new()),
        V::Int(n) => Ok(n.to_string()),
        V::Float(n) if n.is_nan() => Ok("NAN".into()),
        V::Float(n) if *n == f64::INFINITY => Ok("INF".into()),
        V::Float(n) if *n == f64::NEG_INFINITY => Ok("-INF".into()),
        V::Float(n) => Ok(n.to_string()),
        _ => Err(format!("string conversion of {}", v.kind())),
    }
}
fn key(v: &V) -> R<Key> {
    match v {
        V::Bytes(s) => Ok(Key::bytes(s.as_bytes())),
        V::Int(n) => Ok(Key::int(*n)),
        V::Bool(b) => Ok(Key::int(i64::from(*b))),
        _ => Ok(Key::bytes(string(v)?.as_bytes())),
    }
}
fn yes(v: &V) -> R<bool> {
    super::truth(v).map_err(|_| "truth conversion".into())
}
fn lookup(m: &Vars, n: &str) -> V {
    m.get(n).map_or(V::Null, V::share)
}
fn values(v: &V) -> R<Vec<(V, V)>> {
    let V::Array(a) = v else {
        return Err(format!("not iterable: {}", v.kind()));
    };
    (0..a.len())
        .map(|i| {
            let (k, v) = a.entry(i).ok_or("array invariant")?;
            let k = match k.as_int() {
                Some(n) => V::Int(n),
                None => V::Bytes(
                    ByteString::from_bytes(k.as_bytes().ok_or("key")?, OUTPUT_LIMIT)
                        .map_err(|_| "key limit")?,
                ),
            };
            Ok((k, v.share()))
        })
        .collect()
}
// Declarations retain the imports visible at their definition. Empty scopes
// need no allocation, and only a later use statement can detach a snapshot.
#[derive(Clone, Default)]
struct Imports(Option<Rc<Map<String, String>>>);
impl Imports {
    fn get(&self, name: &str) -> Option<&String> {
        self.0.as_ref()?.get(&name.to_ascii_lowercase())
    }
    fn insert(&mut self, alias: String, target: String) {
        Rc::make_mut(self.0.get_or_insert_with(Rc::default)).insert(alias, target);
    }
}
#[derive(Clone, Default)]
struct Context(Rc<Scope>);
impl std::ops::Deref for Context {
    type Target = Scope;
    fn deref(&self) -> &Scope {
        &self.0
    }
}
impl std::ops::DerefMut for Context {
    fn deref_mut(&mut self) -> &mut Scope {
        Rc::make_mut(&mut self.0)
    }
}
// A predicted method may re-enter or outlive its caller in a generator.
// Share only lexical metadata. Any rebinding detaches the frame's scope.
#[derive(Clone, Default)]
struct Scope {
    ticks: usize,
    returns_ref: bool,
    declaration_line: Option<u32>,
    closing_line: Option<u32>,
    doc_comment: Option<Rc<[u8]>>,
    closure_container: String,
    capture_order: Vec<String>,
    deprecated: Option<Code>,
    static_function: bool,
    final_function: bool,
    method_closure: bool,
    function_closure: bool,
    file: Rc<PathBuf>,
    source: Option<usize>,
    ns: String,
    aliases: Imports,
    imported_functions: Imports,
    imported_constants: Imports,
    class: String,
    called: String,
    method: String,
    function: String,
    alias_name: Option<String>,
    property: String,
}
impl Context {
    fn exposed_function_name(&self) -> &str {
        self.alias_name.as_deref().unwrap_or(&self.function)
    }

    fn resolve(&self, n: &str) -> String {
        if n.eq_ignore_ascii_case("self") {
            return self.class.clone();
        }
        if n.eq_ignore_ascii_case("static") {
            return self.called.clone();
        }
        let first = n.split('\\').next().unwrap_or("");
        if let Some(alias) = self.aliases.get(first) {
            format!("{alias}{}", &n[first.len()..])
        } else {
            qualify(&self.ns, n)
        }
    }
}
#[derive(Default)]
struct Frame {
    entry: bool,
    live: iteration::Positions,
    suppression: usize,
    capture_return_reference: bool,
    in_constant_initializer: bool,
    declared_constants: Vars,
    ctx: Context,
    vars: symbols::Symbols,
    args: Rc<[V]>,
    parameters: Option<parametros::Parameters>,
    locals: Map<String, (Rc<PathBuf>, usize)>,
}
impl Frame {
    fn for_call(ctx: Context, args: Rc<[V]>, capture_return_reference: bool, capacity: usize) -> Self {
        Self {
            entry: false,
            live: iteration::Positions::default(),
            suppression: 0,
            capture_return_reference,
            in_constant_initializer: false,
            declared_constants: Vars::new(),
            ctx,
            vars: symbols::Symbols::with_capacity(capacity),
            args,
            parameters: None,
            locals: Map::new(),
        }
    }
}
// Generator status depends only on the immutable tokens. Calls and
// reflection consult the same lazy flag, never the suspended frame.
#[derive(Clone)]
struct Body {
    code: Code,
    generator: OnceCell<bool>,
    integer_update: OnceCell<Option<integer_update::Plan>>,
}
impl Body {
    fn new(code: Code) -> Self {
        Self {
            code,
            generator: OnceCell::new(),
            integer_update: OnceCell::new(),
        }
    }
    fn is_generator(&self) -> bool {
        *self
            .generator
            .get_or_init(|| generators::yields(&self.code))
    }
}
struct Accessor {
    ctx: Context,
    attributes: Code,
    body: Body,
    parameter: String,
    parameter_contract: Option<call_types::Contract>,
    sensitive_parameter: bool,
    result_contract: Option<Rc<call_types::ResultContract>>,
    short: bool,
}
struct Function {
    contract: Option<Rc<contracts::Prototype>>,
    attributes: Code,
    typed: bool,
    result_contract: Option<Rc<call_types::ResultContract>>,
    ctx: Context,
    params: parametros::Parameters,
    body: Body,
    captures: Vars,
    visibility: String,
}
#[derive(Default)]
struct Class {
    modifiers: Map<String,contracts::Modifiers>,
    cases: Vec<String>,
    enum_backing: Option<String>,
    enum_values: Vars,
    enum_validated: bool,
    signatures: Map<String, Rc<Function>>,
    is_abstract: bool,
    attributes: Option<reflection_attributes::Declaration>,
    property_attributes: Map<String, reflection_attributes::Declaration>,
    constant_attributes: Map<String, reflection_attributes::Declaration>,
    doc_comment: Option<Rc<[u8]>>,
    origin: Option<(Rc<PathBuf>, u32, u32)>,
    member_comments: Map<String, Rc<[u8]>>,
    hooks: Map<(String, bool), Rc<Accessor>>,
    hook_contract: property_hooks::Contracts,
    methods: Map<String, Rc<Function>>,
    method_order: Vec<String>,
    trait_aliases: Vec<(String, String)>,
    base: String,
    interfaces: Vec<String>,
    fields: Vars,
    declared: String,
    visibility: Map<String, String>,
    set_visibility: Map<String, property_access::Setter>,
    allow_dynamic: bool,
    readonly_class: bool,
    field_order: Vec<String>,
    property_order: Vec<String>,
    field_types: Map<String, String>,
    field_contracts: Map<String, (call_types::Contract, Context)>,
    field_defaults: Map<String, field_defaults::FieldDefault>,
    no_field_default: HashSet<String>,
    static_order: Vec<String>,
    static_contracts: Map<String, static_links::StaticContract>,
    static_defaults: Vars,
    statics: Vars,
    constants: Vars,
    constant_order: Vec<String>,
    constant_access: Map<String, &'static str>,
    constant_declarations: Map<String, class_constants::Declaration>,
    kind: String,
}
struct Names<'a>(
    &'a Map<ObjectId, String>,
    &'a Map<String, Class>,
    &'a Map<ObjectId, object_map_store::Store>,
    &'a Map<ObjectId, lazy_objects::State>,
    &'a Map<ObjectId, array_object::Storage>,
    &'a Map<ObjectId, streams::Stream>,
);
impl super::var_dump::RuntimeNames for Names<'_> {
    fn resource(&self, id: ObjectId) -> Option<(i64, bool)> {
        self.5.get(&id).map(|stream| (stream.number,stream.open()))
    }
    fn array_object_storage(&self, id: ObjectId) -> Option<&V> {
        self.4.get(&id).map(|storage| &storage.value)
    }
    fn lazy_label(&self, id: ObjectId) -> Option<&[u8]> {
        self.3.get(&id)?.label()
    }
    fn lazy_instance(&self, id: ObjectId) -> Option<&V> {
        self.3.get(&id)?.instance()
    }
    fn field_type(&self, id: ObjectId, key: &[u8]) -> Option<&str> {
        let mut name = self.0.get(&id)?;
        let key = std::str::from_utf8(key).ok()?;
        while let Some(class) = self.1.get(&name.to_ascii_lowercase()) {
            if class.fields.contains_key(key) {
                return class.field_types.get(key).map(String::as_str);
            }
            name = &class.base;
        }
        None
    }
    fn ordered_fields<'a>(
        &'a self, id: ObjectId, fields: &'a [(ByteString, V)],
    ) -> Option<Vec<(&'a [u8], &'a V)>> {
        dump_fields::with_missing_types(self, id, fields)
    }
    fn is_enum(&self, id: ObjectId) -> bool {
        self.0
            .get(&id)
            .and_then(|n| self.1.get(&n.to_ascii_lowercase()))
            .is_some_and(|c| c.kind == "enum")
    }
    fn map_entries(&self, id: ObjectId) -> Option<Vec<(&V, &V)>> {
        if !self.0.get(&id)?.eq_ignore_ascii_case("WeakMap") {
            return None;
        }
        Some(self.2.get(&id)?.entries().map(|(_, key, value)| (key, value)).collect())
    }
    fn class_name(&self, id: ObjectId) -> Option<&str> {
        let name = self.0.get(&id)?;
        if name.eq_ignore_ascii_case("stdClass") {
            return Some("stdClass");
        }
        if let Some(display) = anonymous_classes::display(name) {
            return Some(display);
        }
        Some(
            self.1
                .get(&name.to_ascii_lowercase())
                .map_or(name.as_str(), |c| c.declared.as_str()),
        )
    }
    fn field_owner(&self, id: ObjectId, k: &[u8]) -> Option<(&str, &str)> {
        let mut name = self.0.get(&id)?;
        let field = std::str::from_utf8(k).ok()?;
        while let Some(c) = self.1.get(&name.to_ascii_lowercase()) {
            if c.fields.contains_key(field) {
                return Some((&c.declared, c.visibility.get(field)?));
            }
            name = &c.base;
        }
        None
    }
}
struct Request {
    exit_status: Option<i32>,
    skip_finalizers: bool,
    predict: bool,
    types: tipos::TypePredictor,
    methods: predictor::Methods,
    units: Units,
    class_links: unit_linking::Classes,
    spl: Map<ObjectId, spl::State>,
    multiple_iterators: Map<ObjectId, multiple_iterator::State>,
    active_multiple_iterators: HashSet<ObjectId>,
    thrown: Option<V>,
    rendering_throwables: HashSet<ObjectId>,
    zones: Map<ObjectId, String>,
    dates: Map<ObjectId, (i64, u32)>,
    weak_refs: Map<ObjectId, ObjectId>,
    finalized: HashSet<ObjectId>,
    clone_writes: Map<ObjectId, HashSet<String>>,
    lazy_objects: Map<ObjectId, lazy_objects::State>,
    debug_active: HashSet<ObjectId>,
    json_error: Option<json_values::Failure>,
    object_maps: Map<ObjectId, object_map_store::Store>,
    array_objects: Map<ObjectId, array_object::Storage>,
    generators: Map<ObjectId, generators::Generator>,
    fibers: Map<ObjectId, fibers::State>,
    active_fibers: Vec<V>,
    fiber_error_reporting: Map<ObjectId, i32>,
    silence_base: Option<(i32, i32)>,
    closing_fiber: usize,
    iterators: Map<ObjectId, (Vec<(V, V)>, usize)>,
    settings: crate::ini::Settings,
    reflected_classes: Map<ObjectId, String>,
    reflected_types: Map<ObjectId, reflection_types::ReflectedType>,
    reflected_hooks: Map<ObjectId, Rc<Accessor>>,
    reflected_native: Map<ObjectId, reflection_native::NativeReflection>,
    native_parameters: Map<ObjectId, reflection_native::NativeParameter>,
    parameters: Map<ObjectId, (Rc<Function>, usize)>,
    active_hooks: HashSet<(ObjectId, String, &'static str)>,
    shutdown: Vec<Rc<shutdown::DeferredCall>>,
    locale: String,
    timezone: String,
    root: PathBuf,
    heap: Heap,
    mode: ArrayMode,
    declared: Vars,
    globals: symbols::Symbols,
    environment: Map<String, Option<String>>,
    ticks: ticks::Dispatcher,
    tokenizer: string_natives::Tokenizer,
    constants: Registry,
    resolving_constants: Vec<class_constants::Resolution>,
    resolving_field_defaults: Vec<(String, String, usize)>,
    aliases: Map<String, String>,
    classes: Map<String, Class>,
    declared_types: Vec<(String, String)>,
    objects: Map<ObjectId, String>,
    named_callbacks: Map<ObjectId, (Context, String)>,
    trampolines: Map<ObjectId, trampolines::Trampoline>,
    closures: Map<ObjectId, Rc<Function>>,
    locals: Map<(Rc<PathBuf>, usize), V>,
    functions: Map<String, Rc<Function>>,
    stack: Vec<V>,
    autoloading: HashSet<String>,
    // Preserve include order for userland and index only paths already
    // checked by path(). Never bypass canonicalization or a fresh read.
    files: Vec<Rc<PathBuf>>,
    included: HashSet<Rc<PathBuf>>,
    output: Vec<u8>,
    buffers: Vec<(usize, V)>,
    in_buffer: bool,
    status: Option<i64>,
    streams: Map<ObjectId, streams::Stream>,
    user_wrappers: Map<String, String>,
    include_path: String,
    next_stream: i64,
    handlers: Map<String, Vec<V>>,
    error_masks: Vec<i32>,
    handling_warning: bool,
    active_deprecations: HashSet<String>,
    last_diagnostic: Option<diagnostic_events::LastDiagnostic>,
    reflections: Map<ObjectId, Rc<Function>>,
    reflected_attributes: Map<ObjectId, reflection_attributes::Reflected>,
    call_trace: call_trace::CallTrace,
    sensitive_values: Map<ObjectId, V>,
    property_references: Map<crate::ReferenceId, Vec<property_references::Owner>>,
    depth: usize,
    #[cfg(feature = "transformer-lab")]
    peak_depth: usize,
    collect_at: usize,
    observes_collection: bool,
    tracks_finalizer_boundaries: bool,
    finalizing_write: bool,
    explicit_collection_depth: Option<usize>,
    explicit_collection_values: Vec<V>,
    explicit_collection_running: bool,
    work: usize,
    remaining: usize,
    loads: usize,
}
enum Flow {
    Jump(String),
    Next,
    Return(V),
    Break,
    Continue,
}
pub fn run(
    source: Vec<u8>,
    file: PathBuf,
    mode: ArrayMode,
    settings: crate::ini::Settings,
) -> R<Vec<u8>> {
    run_configured(source, file, mode, settings, true, false)
}

/// The diagnostic switch toggles only request-local predictions. The normal
/// execution path never prints statistics or changes the input program.
pub fn run_configured(
    source: Vec<u8>,
    file: PathBuf,
    mode: ArrayMode,
    settings: crate::ini::Settings,
    predict: bool,
    report: bool,
) -> R<Vec<u8>> {
    run_configured_status(source,file,mode,settings,predict,report).map(|(bytes,_)|bytes)
}
pub fn run_configured_status(
    source: Vec<u8>,
    file: PathBuf,
    mode: ArrayMode,
    settings: crate::ini::Settings,
    predict: bool,
    report: bool,
) -> R<(Vec<u8>,i32)> {
    if source.len() > SOURCE_LIMIT {
        return Err("source limit".into());
    }
    with_worker(false, move |_| {
        execute_request(source, file, mode, settings, predict, report, None, None)
    })
}

/// One sequential worker. Cached syntax cannot outlive this thread.
pub struct Worker {
    cache: Option<Shared>,
}

pub fn with_worker<T: Send + 'static>(
    cached: bool,
    f: impl FnOnce(&mut Worker) -> R<T> + Send + 'static,
) -> R<T> {
    // Keep a dedicated stack and the same per-request nesting limits.
    std::thread::Builder::new()
        .stack_size(48 * 1024 * 1024)
        .spawn(move || f(&mut Worker { cache: cached.then(Shared::default) }))
        .map_err(|_| "unit stack")?
        .join()
        .map_err(|_| "unit worker failed")?
}

impl Worker {
    pub fn run(
        &mut self,
        source: Vec<u8>,
        file: PathBuf,
        mode: ArrayMode,
        settings: crate::ini::Settings,
        predict: bool,
    ) -> R<Vec<u8>> {
    self.run_status(source,file,mode,settings,predict).map(|(bytes,_)|bytes)
}
    pub fn run_status(
        &mut self,
        source: Vec<u8>,
        file: PathBuf,
        mode: ArrayMode,
        settings: crate::ini::Settings,
        predict: bool,
    ) -> R<(Vec<u8>,i32)> {
        if source.len() > SOURCE_LIMIT {
            return Err("source limit".into());
        }
        execute_request(source, file, mode, settings, predict, false, self.cache.clone(), None)
    }

    pub fn clear(&mut self) {
        if self.cache.is_some() {
            self.cache = Some(Shared::default());
        }
    }

    pub fn stats(&self) -> String {
        self.cache.as_ref().map(Shared::stats).unwrap_or_default()
    }
}

fn execute_request(
    source: Vec<u8>,
    file: PathBuf,
    mode: ArrayMode,
    settings: crate::ini::Settings,
    predict: bool,
    report: bool,
    shared: Option<Shared>,
    _observation: Option<&mut LabMeasurement>,
) -> R<(Vec<u8>,i32)> {
    let root = file.parent().ok_or("missing root")?.to_owned();
    let file = Rc::new(file);
    let mut units = Units::default();
    units.shared = shared;
    let mut req = Request {
        exit_status: None,
        skip_finalizers: false,
        predict,
        types: Default::default(),
        methods: predictor::Methods::new(predict),
        units,
        class_links: Default::default(),
        spl: Map::new(),
        multiple_iterators: Map::new(),
        active_multiple_iterators: HashSet::new(),
        thrown: None,
        rendering_throwables: HashSet::new(),
        zones: Map::new(),
        dates: Map::new(),
        weak_refs: Map::new(),
        finalized: HashSet::new(),
        clone_writes: Map::new(),
        lazy_objects: Map::new(),
        debug_active: HashSet::new(),
        json_error: None,
        object_maps: Map::new(),
        array_objects: Map::new(),
        generators: Map::new(),
        fibers: Map::new(),
        active_fibers: Vec::new(),
        fiber_error_reporting: Map::new(),
        silence_base: None,
        closing_fiber: 0,
        iterators: Map::new(),
        settings,
        root,
        active_hooks: HashSet::new(),
        reflected_classes: Map::new(),
        reflected_types: Map::new(),
        reflected_hooks: Map::new(),
        reflected_native: Map::new(),
        native_parameters: Map::new(),
        parameters: Map::new(),
        shutdown: vec![],
        locale: "en_US_POSIX".into(),
        timezone: "UTC".into(),
        heap: Heap::new(4096, 256, 64 * 1024 * 1024),
        mode,
        declared: Map::new(),
        globals: symbols::Symbols::default(),
        environment: Map::new(),
        ticks: ticks::Dispatcher::default(),
        tokenizer: string_natives::Tokenizer::default(),
        constants: Registry::new(),
        resolving_constants: Vec::new(),
        resolving_field_defaults: Vec::new(),
        aliases: Map::new(),
        classes: Map::new(),
        declared_types: Vec::new(),
        objects: Map::new(),
        named_callbacks: Map::new(),
        trampolines: Map::new(),
        closures: Map::new(),
        locals: Map::new(),
        functions: Map::new(),
        stack: Vec::new(),
        autoloading: HashSet::new(),
        files: vec![file.clone()],
        included: HashSet::from([file.clone()]),
        output: Vec::new(),
        buffers: Vec::new(),
        in_buffer: false,
        status: None,
        streams: Map::new(),
        user_wrappers: Map::new(),
        include_path: ".:".into(),
        next_stream: 5,
        handlers: Map::new(),
        error_masks: Vec::new(),
        handling_warning: false,
        active_deprecations: HashSet::new(),
        last_diagnostic: None,
        reflections: Map::new(),
        reflected_attributes: Map::new(),
        call_trace: Default::default(),
        sensitive_values: Map::new(),
        property_references: Map::new(),
        depth: 0,
        #[cfg(feature = "transformer-lab")]
        peak_depth: 0,
        collect_at: 1,
        observes_collection: false,
        tracks_finalizer_boundaries: false,
        finalizing_write: false,
        explicit_collection_depth: None,
        explicit_collection_values: Vec::new(),
        explicit_collection_running: false,
        work: 1_000_000,
        remaining: 8 * 1024 * 1024,
        loads: 0,
    };
    for k in [
        "$_SERVER",
        "$_POST",
        "$_GET",
        "$_FILES",
        "$_REQUEST",
        "$_COOKIE",
        "$_ENV",
        "$GLOBALS",
    ] {
        req.globals.insert(k.into(), V::Array(req.array()));
    }
    let mut frame = Frame { entry: true, ..Frame::default() };
    let origin = req.call_trace.source(file.clone(), &source);
    frame.ctx.source = Some(origin);
    frame.ctx.file = file;
    frame.vars.insert("$argc".into(), V::Int(1));
    frame.vars.insert("$argv".into(), req.list(&[text(&frame.ctx.file.to_string_lossy())?])?);
    let unit = req.units.prepare(source)?;
    req.call_trace.register_declarations(origin, &unit);
    req.observes_collection = gc_boundaries::mentions_collection(&unit.code);
    req.tracks_finalizer_boundaries = gc_boundaries::declares_destructor(&unit.code);
    req.index_classes(&frame.ctx, &unit.code);
    if unit.globals {
        req.bind_imports(&mut frame, &unit.code)?;
    }
    let entry = match req.validate_unit_initializers(&frame.ctx, &unit.code)
        .and_then(|()| req.index_functions(&frame.ctx, &unit.code))
        .and_then(|()| req.block(&mut frame, &unit.code))
    {
        Ok(Flow::Jump(_)) => Err("unresolved label".into()),
        result => result.map(|_| ()),
    };
    let entry = if entry.is_err() && req.thrown.is_some() && !req.generators.is_empty() {
        let collection = req.collect_reachable(&frame, false);
        if collection.is_err() { collection } else { entry }
    } else {
        entry
    };
    req.complete_phase(entry)?;
    let status = req.exit_status.take().unwrap_or(0);
    let mut status = req.run_shutdown(status)?;
    for _ in 0..4096 {
        if req.skip_finalizers { break; }
        let Some(id) = req.finalizers(false).pop() else {
            break;
        };
        let outcome = req.destruct(id);
        req.complete_phase(outcome)?;
        if let Some(code) = req.exit_status.take() {
            status = code;
        }
    }
    if !req.skip_finalizers && !req.finalizers(false).is_empty() {
        return Err("destructor limit".into());
    }
    if !req.skip_finalizers {
        let outcome = req.close_generators(true);
        req.complete_phase(outcome)?;
    }
    while !req.buffers.is_empty() {
        let outcome = req.finish_buffer(false);
        req.complete_phase(outcome)?;
    }
    status = req.exit_status.take().unwrap_or(status);
    #[cfg(any(test, feature = "transformer-lab"))]
    if let Some(signals) = _observation.filter(|_| status == 0 && predict) {
        signals.signals = observation::snapshot(&req);
        signals.outcome = req.methods.policy.outcome;
        #[cfg(feature = "transformer-lab")]
        {
            signals.training = observation::training_snapshot(&req);
        }
    }
    if report {
        let (hits, misses) = req.types.counts();
        eprintln!(
            "predictor methods={} misses={} types={} misses={} skipped={} units={} scans={}",
            req.methods.hits, req.methods.misses, hits, misses, req.methods.skipped, req.units.hits, req.units.scans
        );
    }
    Ok((req.output,status))
}
impl Request {
    fn visible(&self, id: ObjectId, key: &str, f: &Frame) -> bool {
        use super::var_dump::RuntimeNames;
        let table = Names(&self.objects, &self.classes, &self.object_maps, &self.lazy_objects, &self.array_objects, &self.streams);
        let visibility = self.hooked_field_visibility(f, id, key)
            .or_else(|| table.field_owner(id, key.as_bytes()));
        let Some((owner, visibility)) = visibility else { return true };
        let caller = &f.ctx.class;
        match visibility {
            "private" => owner.eq_ignore_ascii_case(caller),
            "protected" => {
                let owner = self.objects.get(&id)
                    .and_then(|class| self.reflected_property_owner(class,key))
                    .map_or(owner,|decl| self.setter_owner(decl,key,property_access::Setter::Protected));
                !caller.is_empty() && (self.is_a(caller, owner) || self.is_a(owner, caller))
            }
            _ => true,
        }
    }
    // Only the outer statement boundary has no callers or evaluation
    // temporaries. Keep captured values alive until their closures are retired.
    fn bind_imports(&mut self, frame: &mut Frame, code: &Tokens) -> R<()> {
        // Bind imported globals to the same cells as the entry frame.
        fn imports(t: &Tokens, out: &mut HashSet<String>, dimensions: &mut HashSet<String>) {
            for (i, x) in t.iter().enumerate() {
                if x.s() == "global" {
                    for p in parts(&t[i + 1..i + 1 + seek(&t[i + 1..], ";").unwrap_or(0)]) {
                        if p.len() == 1 && p[0].s().starts_with('$') {
                            out.insert(p[0].s().into());
                        }
                    }
                }
                if x.s() == "$GLOBALS" && s(t, i + 1) == "[" {
                    if let Some(name) = variable_names::literal_global_name(t[i + 1].body()) {
                        dimensions.insert(name);
                    }
                }
                if !x.body().is_empty() {
                    imports(x.body(), out, dimensions)
                }
            }
        }
        let mut keys = HashSet::new();
        let mut dimensions = HashSet::new();
        imports(code, &mut keys, &mut dimensions);
        for k in keys.union(&dimensions) {
            if self.globals.contains_key(k) {
                continue;
            }
            let initial = frame.vars.get(k).map_or_else(
                || if keys.contains(k) { V::Null } else { V::Undefined },
                V::share,
            );
            if matches!(initial, V::Undefined) {
                self.globals.insert(k.clone(), V::Undefined);
                frame.vars.insert(k.clone(), V::Undefined);
                continue;
            }
            let id = self.heap.reference_for(&initial).map_err(|_| "global limit")?;
            self.globals.insert(k.clone(), V::Reference(id));
            frame.vars.insert(k.clone(), V::Reference(id));
        }
        Ok(())
    }
    fn raise_error<T>(&mut self, msg: String) -> R<T> {
        self.thrown = Some(self.new_object("Error", vec![text(&msg)?])?);
        Err(msg)
    }
    fn finalizers(&self, collect: bool) -> Vec<ObjectId> {
        let close_generators = collect && self.observes_collection && !self.generators.is_empty();
        if !close_generators && self.fibers.is_empty()
            && !self.classes.values().any(|c| c.methods.contains_key("__destruct"))
        {
            return Vec::new();
        }
        let mut ids: Vec<_> = self
            .objects
            .iter()
            .filter_map(|(id, c)| {
                (!self.finalized.contains(id) && !self.lazy_objects.contains_key(id)
                    && (self.fibers.get(id).is_some_and(fibers::State::needs_close)
                        || close_generators && self.generators.get(id).is_some_and(generators::Generator::needs_close)
                        || self.method(c, "__destruct").is_some()))
                    .then_some(*id)
            })
            .collect();
        ids.sort_by_key(|id| self.heap.object_display_handle(*id).unwrap_or_default());
        ids
    }
    fn destruct(&mut self, id: ObjectId) -> R<()> {
        self.finalized.insert(id);
        if self.fibers.get(&id).is_some_and(fibers::State::needs_close) {
            return self.force_close_fiber(id);
        }
        if self.generators.get(&id).is_some_and(generators::Generator::needs_close) {
            return self.force_close_generator(id);
        }
        self.dispatch(&Frame::default(), &V::Object(id), "__destruct", vec![])?;
        Ok(())
    }
    fn collect_statement(&mut self, f: &Frame) -> R<()> {
        let ordinary_boundary = self.tracks_finalizer_boundaries
            && self.depth == self.explicit_collection_depth()
            && !self.finalizing_write;
        if (self.depth != self.collect_at && !ordinary_boundary) || self.heap.live_slots() == 0 {
            return Ok(());
        }
        self.collect_reachable(f, self.observes_collection || ordinary_boundary)
    }
    fn collect_reachable(&mut self, f: &Frame, preserve_cycles: bool) -> R<()> {
        self.collect_at_boundary(f, preserve_cycles, None)
    }
    fn collect_at_boundary(
        &mut self, f: &Frame, preserve_cycles: bool, mut count: Option<&mut usize>,
    ) -> R<()> {
        loop {
            let mut roots: Vec<&V> = self
                .globals
                .values()
                .chain(self.declared.values())
                .chain(f.vars.values())
                .chain(f.declared_constants.values())
                .chain(f.args.iter())
                .chain(self.locals.values())
                .chain(self.stack.iter())
                .chain(&self.explicit_collection_values)
                .collect();
            self.ticks.roots(&mut roots);
            roots.extend(self.thrown.iter());
            roots.extend(&self.active_fibers);
            let mut entries = vec![];
            let mut owned = vec![];
            self.call_trace.roots(&mut roots, &mut entries);
            entries.extend(self.sensitive_values.iter().map(|(&owner, value)| (owner, owner, value)));
            for (&id, state) in &self.fibers {
                let mut values = Vec::new();
                state.roots(&mut values);
                if self.observes_collection {
                    owned.extend(values.into_iter().map(|value| (id, value)));
                } else {
                    entries.extend(values.into_iter().map(|value| (id, id, value)));
                }
            }
            for (&id, storage) in &self.array_objects {
                if self.observes_collection {
                    owned.push((id, &storage.value));
                } else {
                    entries.push((id, id, &storage.value));
                }
            }
            for (&id, state) in &self.lazy_objects {
                if let Some(value) = state.ownership() {
                    if self.observes_collection {
                        owned.push((id, value));
                    } else {
                        entries.push((id, id, value));
                    }
                }
            }
            for (id, map) in &self.object_maps {
                for (key, k, v) in map.entries() {
                    if self
                        .objects
                        .get(id)
                        .is_some_and(|n| n.eq_ignore_ascii_case("WeakMap"))
                    {
                        entries.push((*id, key, v))
                    } else {
                        entries.push((*id, *id, k));
                        entries.push((*id, *id, v))
                    }
                }
            }
            for (&owner, state) in &self.multiple_iterators {
                entries.extend(state.iterators().map(|value| (owner, owner, value)));
            }
            for holder in self.spl.values() {
                roots.extend(&holder.inner)
            }
            for (&owner, generator) in &self.generators {
                if self.observes_collection {
                    let mut values = Vec::new();
                    generator.roots(&mut values);
                    owned.extend(values.into_iter().map(|value| (owner, value)));
                } else {
                    generator.roots(&mut roots);
                }
            }
            for (items, _) in self.iterators.values() {
                for (k, v) in items {
                    roots.push(k);
                    roots.push(v)
                }
            }
            for c in self.classes.values() {
                roots.extend(c.fields.values());
                roots.extend(c.statics.values());
                roots.extend(c.static_defaults.values());
                roots.extend(c.constants.values());
            }
            if self.observes_collection {
                for (&owner, callable) in self.closures.iter().chain(self.reflections.iter()) {
                    owned.extend(callable.captures.values().map(|value| (owner, value)));
                }
                for callable in self.functions.values() {
                    roots.extend(callable.captures.values());
                }
            } else {
                for callable in self.closures.values().chain(self.reflections.values()).chain(self.functions.values()) {
                    roots.extend(callable.captures.values());
                }
            }
            for (&owner, trampoline) in &self.trampolines {
                if self.observes_collection {
                    owned.push((owner, &trampoline.target));
                } else {
                    entries.push((owner, owner, &trampoline.target));
                }
            }
            for stack in self.handlers.values() {
                roots.extend(stack)
            }
            for (_, cb) in &self.buffers {
                roots.push(cb)
            }
            for call in &self.shutdown {
                call.roots(&mut roots);
            }
            let finalizers = self.finalizers(true);
            let result = if self.observes_collection || count.is_some() {
                self.heap.collect_unit_cycles(roots, entries, &owned, &finalizers, self.work, preserve_cycles, count.as_deref_mut())
            } else {
                self.heap.collect_units(roots, entries, &finalizers, self.work)
            };
            let (pending, work) = result.map_err(|_| "unit collection")?;
            self.work = self.work.checked_sub(work).ok_or("collection work")?;
            if let Some(id) = pending {
                self.destruct(id)?
            } else {
                break;
            }
        }
        self.weak_refs.retain(|id, _| self.heap.is_live(*id));
        self.finalized.retain(|id| self.heap.is_live(*id));
        self.zones.retain(|id, _| self.heap.is_live(*id));
        self.dates.retain(|id, _| self.heap.is_live(*id));
        self.lazy_objects.retain(|id, _| self.heap.is_live(*id));
        self.array_objects.retain(|id, _| self.heap.is_live(*id));
        self.object_maps.retain(|id, map| {
            map.retain(|key| self.heap.is_live(key));
            self.heap.is_live(*id)
        });
        self.spl.retain(|id, _| self.heap.is_live(*id));
        self.multiple_iterators.retain(|id, _| self.heap.is_live(*id));
        self.close_generators(false)?;
        self.prune_property_references();
        self.fibers.retain(|id, _| self.heap.is_live(*id));
        self.fiber_error_reporting.retain(|id, _| self.fibers.contains_key(id));
        self.iterators.retain(|id, _| self.heap.is_live(*id));
        self.objects.retain(|id, _| self.heap.is_live(*id));
        self.streams.retain(|id, _| self.heap.is_live(*id));
        self.parameters.retain(|id, _| self.heap.is_live(*id));
        self.reflections.retain(|id, _| self.heap.is_live(*id));
        self.reflected_types.retain(|id, _| self.heap.is_live(*id));
        self.reflected_hooks.retain(|id, _| self.heap.is_live(*id));
        self.reflected_native.retain(|id, _| self.heap.is_live(*id));
        self.native_parameters.retain(|id, _| self.heap.is_live(*id));
        self.reflected_attributes.retain(|id, _| self.heap.is_live(*id));
        self.call_trace.raised.retain(|id, _| self.heap.is_live(*id));
        self.sensitive_values.retain(|id, _| self.heap.is_live(*id));
        self.reflected_classes
            .retain(|id, _| self.heap.is_live(*id));
        self.named_callbacks.retain(|id, _| self.heap.is_live(*id));
        self.trampolines.retain(|id, _| self.heap.is_live(*id));
        self.closures.retain(|id, _| self.heap.is_live(*id));
        Ok(())
    }
    fn enter(&mut self, cost: usize) -> R<()> {
        self.work = self.work.checked_sub(cost).ok_or("unit work limit")?;
        if self.depth >= UNIT_DEPTH_LIMIT {
            return Err("unit call limit".into());
        }
        self.depth += 1;
        #[cfg(feature = "transformer-lab")]
        {
            self.peak_depth = self.peak_depth.max(self.depth);
        }
        Ok(())
    }
    fn array(&self) -> PhpArray {
        super::empty_array(self.mode)
    }
    fn list(&self, vs: &[V]) -> R<V> {
        let mut a = self.array();
        for v in vs {
            a.append(v.share()).map_err(|_| "array limit")?;
        }
        Ok(V::Array(a))
    }
    fn path(&self, f: &Frame, name: &str) -> R<PathBuf> {
        if name.contains("://") || name.len() > 4096 || name.is_empty() {
            return Err("invalid module path".into());
        }
        let path = f.ctx.file.parent().ok_or("unit folder")?.join(name);
        let p = path.canonicalize().map_err(|_| "module not found")?;
        if !p.starts_with(&self.root) {
            return Err("outside local PHP file set".into());
        }
        Ok(p)
    }
    fn load(&mut self, f: &mut Frame, name: &str, once: bool) -> R<V> {
        if name.contains("://") || name.len() > 4096 || name.is_empty() {
            return Err("invalid module path".into());
        }
        let parent = f.ctx.file.parent().ok_or("unit folder")?;
        let path = crate::compiler::local_files::include_candidate(&self.root, parent, name)
            .canonicalize().map_err(|error| match error.kind() {
                std::io::ErrorKind::NotFound => "module not found",
                std::io::ErrorKind::PermissionDenied => "module permission denied",
                _ => "module path could not be resolved",
            })?;
        if !path.starts_with(&self.root) {
            return Err("outside local PHP file set".into());
        }
        if !matches!(
            path.extension().and_then(|p| p.to_str()),
            Some("php" | "inc" | "phtml")
        ) {
            return Err("module file type".into());
        }
        let info = path
            .metadata()
            .ok()
            .filter(|m| m.is_file())
            .ok_or("module file type")?;
        let path = if let Some(previous) = self.included.get(&path) {
            if once {
                return Ok(V::Bool(true));
            }
            previous.clone()
        } else {
            if self.files.len() >= 512 {
                return Err("unit count".into());
            }
            let path = Rc::new(path);
            self.included.insert(path.clone());
            self.files.push(path.clone());
            path
        };
        self.loads += 1;
        if self.loads > 768 {
            return Err("unit load limit".into());
        }
        let data = self.read_sized(&path, info.len())?;
        self.run_loaded_unit(f, path, data)
    }

    fn run_loaded_unit(&mut self, f: &mut Frame, path: Rc<PathBuf>, data: Vec<u8>) -> R<V> {
        let origin = self.call_trace.source(path.clone(), &data);
        let unit = self
            .units
            .prepare(data)
            .map_err(|e| format!("{} {e}", path.display()))?;
        self.call_trace.register_declarations(origin, &unit);
        let old = std::mem::replace(
            &mut f.ctx,
            Context(Rc::new(Scope {
                file: path,
                source: Some(origin),
                ..Default::default()
            })),
        );
        let level = self.collect_at;
        let result = (|| {
            if self.depth == level + 1 && f.ctx.function.is_empty() && self.autoloading.is_empty() {
                if unit.globals {
                    self.bind_imports(f, &unit.code)?;
                }
                self.collect_at = self.depth + 1;
            }
            self.validate_unit_initializers(&f.ctx, &unit.code)?;
            self.index_functions(&f.ctx, &unit.code)?;
            self.block(f, &unit.code)
        })();
        self.collect_at = level;
        f.ctx = old;
        match result? {
            Flow::Return(v) => Ok(v),
            Flow::Next => Ok(V::Int(1)),
            _ => Err("invalid file flow".into()),
        }
    }
    fn block(&mut self, f: &mut Frame, t: &Tokens) -> R<Flow> {
        self.enter(t.len() + 1)?;
        let mut i = 0;
        let result = self.execute_block(f, t, &mut i);
        self.depth -= 1;
        result.map_err(|e| {
            if e.contains(" at ") {
                e
            } else {
                format!(
                    "{e} at {} byte {}",
                    f.ctx.file.display(),
                    t.get(i).map_or(0, |x| x.pos)
                )
            }
        })
    }
    fn statements(&mut self, f: &mut Frame, t: &Tokens, i: &mut usize) -> R<Flow> {
        while *i < t.len() {
            if *i != 0 {
                self.collect_statement(f)?;
            }
            let a = &t[*i..];
            if self.depth == self.explicit_collection_depth()
                && s(a, 0).trim_start_matches('\\').eq_ignore_ascii_case("gc_collect_cycles")
                && self.function_at(&f.ctx, s(a, 0)).is_none()
                && s(a, 1) == "("
                && a[1].body().is_empty()
                && s(a, 2) == ";"
            {
                self.collect_explicit(f, None)?;
                *i += 3;
                continue;
            }
            if s(a,1)==":" && control::label(s(a,0)) {
                *i+=2;
                continue;
            }
            match s(a, 0) {
                "[" if s(a, 1) == "["
                    || matches!(
                        s(a, 1),
                        "abstract"
                            | "readonly"
                            | "final"
                            | "class"
                            | "trait"
                            | "interface"
                            | "enum"
                            | "function"
                    ) =>
                {
                    *i += 1;
                    continue;
                }
                ";" | "final" | "abstract" | "readonly" => {
                    *i += 1;
                    continue;
                }
                "declare" if s(a, 1) == "(" && ticks::directive(a[1].body()).is_some() => {
                    let rate = ticks::directive(a[1].body()).ok_or("tick directive")??;
                    let (flow, consumed) = self.run_tick_declare(f, rate, &a[2..])?;
                    *i += consumed + 2;
                    if matches!(flow, Flow::Next) {
                        continue;
                    }
                    return Ok(flow);
                }
                "namespace"
                    if a.iter()
                        .find(|t| matches!(t.s(), "{" | ";"))
                        .is_some_and(|x| x.s() == "{") =>
                {
                    let n = seek(a, "{")?;
                    let file = f.ctx.file.clone();
                    let source = f.ctx.source;
                    let ctx = std::mem::replace(
                        &mut f.ctx,
                        Context(Rc::new(Scope {
                            file,
                            source,
                            ns: spelling(&a[1..n]),
                            ..Default::default()
                        })),
                    );
                    let previous_collection = self.collect_at;
                    if self.depth == previous_collection {
                        self.collect_at += 1;
                    }
                    let result = self.block(f, a[n].body());
                    self.collect_at = previous_collection;
                    f.ctx = ctx;
                    *i += n + 1;
                    match result? {
                        Flow::Next => continue,
                        flow => return Ok(flow),
                    }
                }
                "class" | "interface" | "trait" | "enum" => {
                    let b = seek(a, "{")?;
                    let mut start = *i;
                    while start > 0
                        && matches!(s(t, start - 1), "final" | "abstract" | "readonly" | "[")
                    {
                        start -= 1
                    }
                    let prefix = &t[start..*i];
                    if !self.is_linked_class(&f.ctx, &a[0]) {
                        self.declare(f, &a[..b], &a[b], prefix)?;
                    }
                    let id = qualify(&f.ctx.ns, s(a, 1)).to_ascii_lowercase();
                    if let Some(class) = self.classes.get_mut(&id) {
                        class.attributes = reflection_attributes::Declaration::read(prefix, &f.ctx)
                            .map(|attributes| attributes.in_class(&class.declared));
                    }
                    *i += b + 1;
                    self.tick_statement(f)?;
                    continue;
                }
                word if word.eq_ignore_ascii_case("function") && s(a, 1) != "(" => {
                    let b = seek(a, "{")?;
                    let name = qualify(&f.ctx.ns, s(a, 1 + usize::from(s(a, 1) == "&")))
                        .to_ascii_lowercase();
                    let mut start = *i;
                    while start > 0 && s(t, start - 1) == "[" {
                        start -= 1
                    }
                    if !self.is_linked_function(&f.ctx, &a[0]) {
                        let func = self.function(f, &t[start..=*i + b], false)?;
                        if self.functions.insert(name, func).is_some() {
                            return Err("duplicate function".into());
                        }
                    }
                    *i += b + 1;
                    self.tick_statement(f)?;
                    continue;
                }
                "try" if s(a, 1) == "{" => {
                    let (flow, consumed) = self.execute_protected(f, a, None)?;
                    if !matches!(flow, Flow::Next) { return Ok(flow); }
                    *i += consumed;
                    continue;
                }
                "if" => {
                    let mut n = 0;
                    let mut done = false;
                    loop {
                        if s(a, n) == "else" && s(a, n + 1) == "if" {
                            n += 1;
                        }
                        let kw = s(a, n);
                        if !matches!(kw, "if" | "elseif" | "else") {
                            break;
                        }
                        let run = if kw == "else" {
                            !done
                        } else {
                            !done && yes(&self.eval(f, at(a, n + 1)?.body())?)?
                        };
                        n += if kw == "else" { 1 } else { 2 };
                        let (body, next) = if s(a, n) == "{" {
                            (a[n].body(), n + 1)
                        } else {
                            let end = n + seek(a.get(n..).ok_or("condition")?, ";")?;
                            (&a[n..=end], end + 1)
                        };
                        if run {
                            let flow = self.rooted_block(f, body)?;
                            if !matches!(flow, Flow::Next) {
                                return Ok(flow);
                            }
                            done = true
                        }
                        n = next;
                        if !matches!(s(a, n), "else" | "elseif") {
                            break;
                        }
                    }
                    *i += n;
                    continue;
                }
                "switch" if s(a, 1) == "(" && s(a, 2) == "{" => {
                    let key = self.eval(f, a[1].body())?;
                    let mut arms = Vec::new();
                    let mut matched = None;
                    let mut otherwise = None;
                    let mut code = a[2].body();
                    while !code.is_empty() {
                        let colon = seek(code, ":")?;
                        if s(code, 0) == "default" {
                            otherwise = Some(arms.len())
                        } else if s(code, 0) == "case" && colon > 1 {
                            if matched.is_none() {
                                let v = self.eval(f, &code[1..colon])?;
                                let eq = super::binary(Op::LooseEq, &key, &v, OUTPUT_LIMIT)
                                    .map_err(|_| "switch comparison")?;
                                if yes(&eq)? {
                                    matched = Some(arms.len())
                                }
                            }
                        } else {
                            return Err("switch arm".into());
                        }
                        code = &code[colon + 1..];
                        let end = code
                            .iter()
                            .position(|x| matches!(x.s(), "case" | "default"))
                            .unwrap_or(code.len());
                        arms.push(&code[..end]);
                        code = &code[end..];
                    }
                    if let Some(n) = matched.or(otherwise) {
                        for arm in &arms[n..] {
                            match self.block(f, arm)? {
                                Flow::Next => {}
                                Flow::Continue | Flow::Break => break,
                                r => return Ok(r),
                            }
                        }
                    }
                    *i += 3;
                    continue;
                }
                "for" if s(a, 1) == "(" && s(a, 2) == "{" => {
                    let clauses: Vec<_> = a[1].body().split(|x| x.s() == ";").collect();
                    let [init, cond, step] = clauses.as_slice() else {
                        return Err("for syntax".into());
                    };
                    for item in parts(init) {
                        self.eval(f, item)?;
                    }
                    loop {
                        let mut test = V::Bool(true);
                        for item in parts(cond) {
                            test = self.eval(f, item)?;
                        }
                        if !yes(&test)? {
                            break;
                        }
                        drop(test);
                        match self.rooted_block(f, a[2].body())? {
                            Flow::Break => break,
                            v @ (Flow::Return(_) | Flow::Jump(_)) => return Ok(v),
                            _ => {}
                        }
                        for item in parts(step) {
                            self.eval(f, item)?;
                        }
                    }
                    *i += 3;
                    self.tick_statement(f)?;
                    continue;
                }
                "do" if s(a,1)=="{" && s(a,2)=="while" && s(a,3)=="(" && s(a,4)==";" => {
                    loop {
                        match self.rooted_block(f,a[1].body())? {
                            Flow::Break=>break,
                            Flow::Next|Flow::Continue=>{},
                            other=>return Ok(other)
                        }
                        if !yes(&self.eval(f,a[3].body())?)? { break; }
                    }
                    *i+=5;
                    continue;
                }
                "foreach" | "while" => {
                    let h = at(a, 1)?.body();
                    let (block, end) = generators::statement_body(a, 2)?;
                    let body = &block;
                    let flow=self.run_loop(f, &a[0], h, body)?;
                    if !matches!(flow, Flow::Next) {
                        return Ok(flow);
                    }
                    *i += end;
                    self.tick_statement(f)?;
                    continue;
                }
                _ => {}
            }
            let n = seek(a, ";")?;
            let stmt = &a[..n];
            if let Some(token) = stmt.first() { self.call_trace.location(f, token); }
            let body = &stmt[1..];
            match s(stmt, 0) {
                "const" => {
                    for part in parts(body) {
                        if s(part, 1) != "=" {
                            return Err("constant declaration".into());
                        }
                        let value = self.eval_constant_initializer(f, &part[2..])?;
                        let id = qualify(&f.ctx.ns, s(part, 0));
                        if self.declared.insert(id, value).is_some() {
                            return Err("duplicate constant".into());
                        }
                    }
                }
                "global" => {
                    for p in parts(body) {
                        if p.len() != 1 || !s(p, 0).starts_with('$') {
                            return Err("global name".into());
                        }
                        let name = s(p, 0);
                        let value = self.globals.get(name).ok_or("global unavailable")?.share();
                        f.vars.insert(name.into(), value);
                    }
                }
                "static" if s(body, 0).starts_with('$') => {
                    let site = (f.ctx.file.clone(), stmt[0].pos as usize);
                    let name = body[0].s();
                    if !self.locals.contains_key(&site) {
                        let v = if s(body, 1) == "=" {
                            self.eval(f, &body[2..])?
                        } else {
                            V::Null
                        };
                        self.locals.insert(site.clone(), v);
                    }
                    f.vars.insert(name.into(), self.locals[&site].share());
                    f.locals.insert(name.into(), site);
                }
                "namespace" => f.ctx.in_namespace(spelling(body)),
                "use" => { f.ctx.import(body)?; }
                "declare" if s(body, 0) == "(" && s(body[0].body(), 0) == "strict_types" => {
                    self.call_trace.set_strict(&f.ctx, s(body[0].body(), 2) == "1");
                }
                "return" => {
                    let result = if f.ctx.returns_ref {
                        self.reference_return(f, &stmt[0], body)?
                    } else if body.is_empty() {
                        V::Null
                    } else {
                        self.eval(f, body)?
                    };
                    return Ok(Flow::Return(result))
                }
                "goto" if body.len()==1 && control::label(body[0].s()) => return Ok(Flow::Jump(body[0].s().into())),
                name if control::exit_name(name) && !control::exit_callable(body) => return self.terminate(f, body),
                "continue" => return Ok(Flow::Continue),
                "break" => return Ok(Flow::Break),
                "echo" | "print" => {
                    for seg in parts(body) {
                        let val = self.eval(f, seg)?;
                        self.emit_value(f,val)?;
                    }
                }
                "unset" if s(body, 0) == "(" => {
                    let mut destinations = parts(body[0].body()).peekable();
                    while let Some(dest) = destinations.next() {
                        self.assign(f, dest, V::Undefined)?;
                        if destinations.peek().is_some() {
                            self.collect_statement(f)?;
                        }
                    }
                }
                "throw" => return self.throw_expression(f, body),
                name if stmt.len() == 1 && name.starts_with('$') && !variable_names::indirect(name) => {}
                _ => {
                    self.eval(f, stmt)?;
                }
            }
            *i += n + 1;
            if !matches!(s(stmt, 0), "namespace" | "use" | "declare") {
                self.tick_statement(f)?;
            }
        }
        Ok(Flow::Next)
    }
}

impl Request {
    fn read_unit(&mut self, path: &Path) -> R<Vec<u8>> {
        self.read_sized(path, 0)
    }
    fn read_sized(&mut self, path: &Path, hint: u64) -> R<Vec<u8>> {
        let mut data = Vec::new();
        let limit = self.remaining.min(if self.autoloading.is_empty() {
            SOURCE_LIMIT
        } else {
            SOURCE_LIMIT * 8
        });
        // Length can change. Only the freshly read bytes decide acceptance.
        if hint != 0 {
            let _ = data.try_reserve_exact(hint.min(limit as u64) as usize + 1);
        }
        std::fs::File::open(&path)
            .and_then(|file| file.take((limit + 1) as u64).read_to_end(&mut data))
            .map_err(|_| "module read")?;
        if data.len() > limit {
            return Err(format!(
                "module byte limit {} remaining {}",
                path.display(),
                self.remaining
            ));
        }
        self.remaining -= data.len();
        Ok(data)
    }
}
