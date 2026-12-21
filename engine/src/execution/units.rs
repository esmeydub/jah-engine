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
mod builtins;
mod calls;
mod digest;
mod expr;
mod generators;
mod mano_amiga;
mod parametros;
mod pattern;
mod predictor;
mod reflection;
mod spl;
mod tipos;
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
fn seek(t: &Tokens, target: &'static str) -> Result<usize, MissingToken> {
    t.iter()
        .position(|u| u.s() == target)
        .ok_or(MissingToken(target))
}
fn parts(t: &Tokens) -> impl Iterator<Item = &Tokens> {
    t.split(|u| u.s() == ",").filter(|p| !p.is_empty())
}
fn spelling(t: &Tokens) -> String {
    t.iter().map(T::s).collect()
}
fn qualify(ns: &str, n: &str) -> String {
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
    file: Rc<PathBuf>,
    ns: String,
    aliases: Imports,
    imported_functions: Imports,
    class: String,
    called: String,
    method: String,
    function: String,
    property: String,
}
impl Context {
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
    suppression: usize,
    declared_constants: Vars,
    ctx: Context,
    vars: Vars,
    args: Vec<V>,
    locals: Map<String, (Rc<PathBuf>, usize)>,
}
// Generator status depends only on the immutable tokens. Calls and
// reflection consult the same lazy flag, never the suspended frame.
#[derive(Clone)]
struct Body {
    code: Code,
    generator: OnceCell<bool>,
}
impl Body {
    fn new(code: Code) -> Self {
        Self {
            code,
            generator: OnceCell::new(),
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
    body: Body,
    parameter: String,
    short: bool,
}
struct Function {
    attributes: Code,
    typed: bool,
    ctx: Context,
    params: parametros::Parameters,
    body: Body,
    captures: Vars,
    visibility: String,
}
#[derive(Default)]
struct Class {
    cases: Vec<String>,
    signatures: Map<String, Rc<Function>>,
    is_abstract: bool,
    attributes: Code,
    hooks: Map<(String, bool), Rc<Accessor>>,
    methods: Map<String, Rc<Function>>,
    base: String,
    interfaces: Vec<String>,
    fields: Vars,
    declared: String,
    visibility: Map<String, String>,
    field_order: Vec<String>,
    static_order: Vec<String>,
    static_defaults: Vars,
    statics: Vars,
    constants: Vars,
    kind: String,
}
struct Names<'a>(
    &'a Map<ObjectId, String>,
    &'a Map<String, Class>,
    &'a Map<ObjectId, Map<ObjectId, (V, V, usize)>>,
);
impl super::var_dump::RuntimeNames for Names<'_> {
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
        let mut entries: Vec<_> = self.2.get(&id)?.values().collect();
        entries.sort_by_key(|(_, _, order)| *order);
        Some(entries.into_iter().map(|(k, v, _)| (k, v)).collect())
    }
    fn class_name(&self, id: ObjectId) -> Option<&str> {
        let name = self.0.get(&id)?;
        if name.eq_ignore_ascii_case("stdClass") {
            return Some("stdClass");
        }
        if name.contains("class@anonymous\\0") {
            return Some("class@anonymous");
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
    predict: bool,
    types: tipos::TypePredictor,
    methods: predictor::Methods,
    units: Units,
    spl: Map<ObjectId, spl::State>,
    thrown: Option<V>,
    zones: Map<ObjectId, String>,
    dates: Map<ObjectId, (i64, u32)>,
    weak_refs: Map<ObjectId, ObjectId>,
    finalized: HashSet<ObjectId>,
    ghosts: Map<ObjectId, V>,
    object_maps: Map<ObjectId, Map<ObjectId, (V, V, usize)>>,
    generators: Map<ObjectId, generators::Generator>,
    iterators: Map<ObjectId, (Vec<(V, V)>, usize)>,
    settings: crate::ini::Settings,
    reflected_classes: Map<ObjectId, String>,
    parameters: Map<ObjectId, (Rc<Function>, usize)>,
    active_hooks: HashSet<(ObjectId, String, &'static str)>,
    shutdown: Vec<(V, Vec<V>)>,
    locale: String,
    timezone: String,
    root: PathBuf,
    heap: Heap,
    mode: ArrayMode,
    declared: Vars,
    globals: Vars,
    constants: Registry,
    aliases: Map<String, String>,
    classes: Map<String, Class>,
    objects: Map<ObjectId, String>,
    named_callbacks: Map<ObjectId, (Context, String)>,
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
    streams: Map<ObjectId, (std::io::Cursor<Vec<u8>>, bool, String)>,
    handlers: Map<String, Vec<V>>,
    reflections: Map<ObjectId, Rc<Function>>,
    depth: usize,
    collect_at: usize,
    work: usize,
    remaining: usize,
    loads: usize,
}
enum Flow {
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
    if source.len() > SOURCE_LIMIT {
        return Err("source limit".into());
    }
    with_worker(false, move |_| {
        execute_request(source, file, mode, settings, predict, report, None)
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
        if source.len() > SOURCE_LIMIT {
            return Err("source limit".into());
        }
        execute_request(source, file, mode, settings, predict, false, self.cache.clone())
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
) -> R<Vec<u8>> {
    let root = file.parent().ok_or("missing root")?.to_owned();
    let file = Rc::new(file);
    let mut units = Units::default();
    units.shared = shared;
    let mut req = Request {
        predict,
        types: Default::default(),
        methods: Default::default(),
        units,
        spl: Map::new(),
        thrown: None,
        zones: Map::new(),
        dates: Map::new(),
        weak_refs: Map::new(),
        finalized: HashSet::new(),
        ghosts: Map::new(),
        object_maps: Map::new(),
        generators: Map::new(),
        iterators: Map::new(),
        settings,
        root,
        active_hooks: HashSet::new(),
        reflected_classes: Map::new(),
        parameters: Map::new(),
        shutdown: vec![],
        locale: "en_US_POSIX".into(),
        timezone: "UTC".into(),
        heap: Heap::new(4096, 256, 64 * 1024 * 1024),
        mode,
        declared: Map::new(),
        globals: Map::new(),
        constants: Registry::new(),
        aliases: Map::new(),
        classes: Map::new(),
        objects: Map::new(),
        named_callbacks: Map::new(),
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
        handlers: Map::new(),
        reflections: Map::new(),
        depth: 0,
        collect_at: 1,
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
    let mut frame = Frame::default();
    frame.ctx.file = file;
    let unit = req.units.prepare(source)?;
    if unit.globals {
        req.bind_imports(&mut frame, &unit.code)?;
    }
    req.block(&mut frame, &unit.code)?;
    let mut i = 0;
    while let Some((cb, values)) = req.shutdown.get(i) {
        let cb = cb.share();
        let args = values.iter().map(V::share).collect();
        req.invoke(&cb, args)?;
        i += 1;
    }
    for _ in 0..4096 {
        let Some(id) = req.finalizers().pop() else {
            break;
        };
        req.destruct(id)?;
    }
    if !req.finalizers().is_empty() {
        return Err("destructor limit".into());
    }
    req.close_generators(true)?;
    while !req.buffers.is_empty() {
        req.finish_buffer(false)?;
    }
    if report {
        let (hits, misses) = req.types.counts();
        eprintln!(
            "predictor methods={} misses={} types={} misses={} skipped={} units={} scans={}",
            req.methods.hits, req.methods.misses, hits, misses, req.methods.skipped, req.units.hits, req.units.scans
        );
    }
    Ok(req.output)
}
impl Request {
    fn visible(&self, id: ObjectId, key: &str, f: &Frame) -> bool {
        use super::var_dump::RuntimeNames;
        let table = Names(&self.objects, &self.classes, &self.object_maps);
        let Some((owner, visibility)) = table.field_owner(id, key.as_bytes()) else {
            return true;
        };
        let caller = &f.ctx.class;
        match visibility {
            "private" => owner.eq_ignore_ascii_case(caller),
            "protected" => {
                !caller.is_empty() && (self.is_a(caller, owner) || self.is_a(owner, caller))
            }
            _ => true,
        }
    }
    // Only the outer statement boundary has no callers or evaluation
    // temporaries. Keep captured values alive until their closures are retired.
    fn bind_imports(&mut self, frame: &mut Frame, code: &Tokens) -> R<()> {
        // Bind imported globals to the same cells as the entry frame.
        fn imports(t: &Tokens, out: &mut HashSet<String>) {
            for (i, x) in t.iter().enumerate() {
                if x.s() == "global" {
                    for p in parts(&t[i + 1..i + 1 + seek(&t[i + 1..], ";").unwrap_or(0)]) {
                        if p.len() == 1 && p[0].s().starts_with('$') {
                            out.insert(p[0].s().into());
                        }
                    }
                }
                if !x.body().is_empty() {
                    imports(x.body(), out)
                }
            }
        }
        let mut keys = HashSet::new();
        imports(code, &mut keys);
        for k in keys {
            if self.globals.contains_key(&k) {
                continue;
            }
            let id = self
                .heap
                .reference_for(&lookup(&frame.vars, &k))
                .map_err(|_| "global limit")?;
            self.globals.insert(k.clone(), V::Reference(id));
            frame.vars.insert(k, V::Reference(id));
        }
        Ok(())
    }
    fn raise_error<T>(&mut self, msg: String) -> R<T> {
        self.thrown = Some(self.new_object("Error", vec![text(&msg)?])?);
        Err(msg)
    }
    fn finalizers(&self) -> Vec<ObjectId> {
        if !self
            .classes
            .values()
            .any(|c| c.methods.contains_key("__destruct"))
        {
            return Vec::new();
        }
        let mut ids: Vec<_> = self
            .objects
            .iter()
            .filter_map(|(id, c)| {
                (!self.finalized.contains(id) && self.method(c, "__destruct").is_some())
                    .then_some(*id)
            })
            .collect();
        ids.sort_by_key(|id| self.heap.object_display_handle(*id).unwrap_or_default());
        ids
    }
    fn destruct(&mut self, id: ObjectId) -> R<()> {
        self.finalized.insert(id);
        self.dispatch(&Frame::default(), &V::Object(id), "__destruct", vec![])?;
        Ok(())
    }
    fn collect_statement(&mut self, f: &Frame) -> R<()> {
        if self.depth != self.collect_at || self.heap.live_slots() == 0 {
            return Ok(());
        }
        loop {
            let mut roots: Vec<&V> = self
                .globals
                .values()
                .chain(self.declared.values())
                .chain(f.vars.values())
                .chain(f.args.iter())
                .chain(self.locals.values())
                .chain(self.stack.iter())
                .collect();
            roots.extend(self.ghosts.values());
            let mut entries = vec![];
            for (id, map) in &self.object_maps {
                for (key, (k, v, _)) in map {
                    if self
                        .objects
                        .get(id)
                        .is_some_and(|n| n.eq_ignore_ascii_case("WeakMap"))
                    {
                        entries.push((*id, *key, v))
                    } else {
                        entries.push((*id, *id, k));
                        entries.push((*id, *id, v))
                    }
                }
            }
            for holder in self.spl.values() {
                roots.extend(&holder.inner)
            }
            for g in self.generators.values() {
                g.roots(&mut roots)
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
            for cb in self
                .closures
                .values()
                .chain(self.reflections.values())
                .chain(self.functions.values())
            {
                roots.extend(cb.captures.values());
            }
            for stack in self.handlers.values() {
                roots.extend(stack)
            }
            for (_, cb) in &self.buffers {
                roots.push(cb)
            }
            for (cb, args) in &self.shutdown {
                roots.push(cb);
                roots.extend(args)
            }
            let finalizers = self.finalizers();
            let (pending, work) = self
                .heap
                .collect_units(roots, entries, &finalizers, self.work)
                .map_err(|_| "unit collection")?;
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
        self.ghosts.retain(|id, _| self.heap.is_live(*id));
        self.object_maps.retain(|id, map| {
            map.retain(|key, _| self.heap.is_live(*key));
            self.heap.is_live(*id)
        });
        self.spl.retain(|id, _| self.heap.is_live(*id));
        self.close_generators(false)?;
        self.iterators.retain(|id, _| self.heap.is_live(*id));
        self.objects.retain(|id, _| self.heap.is_live(*id));
        self.streams.retain(|id, _| self.heap.is_live(*id));
        self.parameters.retain(|id, _| self.heap.is_live(*id));
        self.reflections.retain(|id, _| self.heap.is_live(*id));
        self.reflected_classes
            .retain(|id, _| self.heap.is_live(*id));
        self.named_callbacks.retain(|id, _| self.heap.is_live(*id));
        self.closures.retain(|id, _| self.heap.is_live(*id));
        Ok(())
    }
    fn enter(&mut self, cost: usize) -> R<()> {
        self.work = self.work.checked_sub(cost).ok_or("unit work limit")?;
        if self.depth >= 192 {
            return Err("unit call limit".into());
        }
        self.depth += 1;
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
            .canonicalize().map_err(|_| "module not found")?;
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
        let unit = self
            .units
            .prepare(data)
            .map_err(|e| format!("{} {e}", path.display()))?;
        let old = std::mem::replace(
            &mut f.ctx,
            Context(Rc::new(Scope {
                file: path,
                ..Default::default()
            })),
        );
        let level = self.collect_at;
        if self.depth == level + 1 && f.ctx.function.is_empty() && self.autoloading.is_empty() {
            if unit.globals {
                self.bind_imports(f, &unit.code)?;
            }
            self.collect_at = self.depth + 1;
        }
        let result = self.block(f, &unit.code);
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
        let result = self.statements(f, t, &mut i);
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
            if self.depth == self.collect_at
                && s(a, 0) == "gc_collect_cycles"
                && s(a, 1) == "("
                && a[1].body().is_empty()
                && s(a, 2) == ";"
            {
                if *i == 0 {
                    self.collect_statement(f)?
                }
                *i += 3;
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
                "namespace"
                    if a.iter()
                        .find(|t| matches!(t.s(), "{" | ";"))
                        .is_some_and(|x| x.s() == "{") =>
                {
                    let n = seek(a, "{")?;
                    let file = f.ctx.file.clone();
                    let ctx = std::mem::replace(
                        &mut f.ctx,
                        Context(Rc::new(Scope {
                            file,
                            ns: spelling(&a[1..n]),
                            ..Default::default()
                        })),
                    );
                    let result = self.block(f, a[n].body());
                    f.ctx = ctx;
                    *i += n + 1;
                    match result? {
                        Flow::Next => continue,
                        flow => return Ok(flow),
                    }
                }
                "class" | "interface" | "trait" | "enum" => {
                    let b = seek(a, "{")?;
                    self.declare(f, &a[..b], a[b].body())?;
                    let mut start = *i;
                    while start > 0
                        && matches!(s(t, start - 1), "final" | "abstract" | "readonly" | "[")
                    {
                        start -= 1
                    }
                    let prefix = &t[start..*i];
                    let id = qualify(&f.ctx.ns, s(a, 1)).to_ascii_lowercase();
                    if let Some(class) = self.classes.get_mut(&id) {
                        class.is_abstract = seek(prefix, "abstract").is_ok();
                        class.attributes = prefix
                            .iter()
                            .filter(|x| x.s() == "[")
                            .cloned()
                            .collect::<Vec<_>>()
                            .into();
                    }
                    *i += b + 1;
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
                    let func = self.function(f, &t[start..=*i + b], false)?;
                    if self.functions.insert(name, func).is_some() {
                        return Err("duplicate function".into());
                    }
                    *i += b + 1;
                    continue;
                }
                "try" if s(a, 1) == "{" => {
                    let mut n = 2;
                    while s(a, n) == "catch" && s(a, n + 1) == "(" && s(a, n + 2) == "{" {
                        n += 3
                    }
                    let finally = s(a, n) == "finally" && s(a, n + 1) == "{";
                    if n == 2 && !finally {
                        return Err("try requires catch or finally".into());
                    }
                    let mut result = self.block(f, a[1].body());
                    if result.is_err() {
                        if let Some(value) = self.thrown.take() {
                            let class = self.object_class(&value)?;
                            let mut handler = None;
                            for j in (2..n).step_by(3) {
                                let clause = a[j + 1].body();
                                let end = clause
                                    .iter()
                                    .position(|x| x.s().starts_with('$'))
                                    .unwrap_or(clause.len());
                                if clause[..end]
                                    .split(|v| v.s() == "|")
                                    .any(|ty| self.is_a(&class, &f.ctx.resolve(&spelling(ty))))
                                {
                                    if end < clause.len() {
                                        self.assign(f, &clause[end..], value.share())?
                                    }
                                    handler = Some(a[j + 2].body());
                                    break;
                                }
                            }
                            if let Some(body) = handler {
                                result = self.block(f, body)
                            } else {
                                self.thrown = Some(value)
                            }
                        }
                    }
                    if result.is_err() && self.thrown.is_none() {
                        return result;
                    }
                    if finally {
                        let pending = self.thrown.take();
                        match self.block(f, a[n + 1].body())? {
                            Flow::Next => self.thrown = pending,
                            flow => return Ok(flow),
                        }
                        n += 2;
                    }
                    match result? {
                        Flow::Next => {}
                        flow => return Ok(flow),
                    }
                    *i += n;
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
                            let flow = self.block(f, body)?;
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
                        match self.block(f, a[2].body())? {
                            Flow::Break => break,
                            v @ Flow::Return(_) => return Ok(v),
                            _ => {}
                        }
                        for item in parts(step) {
                            self.eval(f, item)?;
                        }
                    }
                    *i += 3;
                    continue;
                }
                "foreach" | "while" => {
                    let h = at(a, 1)?.body();
                    let (block, end) = generators::statement_body(a, 2)?;
                    let body = &block;
                    if s(a, 0) == "foreach" {
                        let j = seek(h, "as")?;
                        let src = self.eval(f, &h[..j])?;
                        let mut cursor = if seek(&h[j + 1..], "&").is_ok() {
                            let mut items = self.array();
                            for (k, v) in values(&src)? {
                                let id = self
                                    .heap
                                    .reference_for(&v)
                                    .map_err(|_| "foreach reference")?;
                                items
                                    .set(key(&k)?, V::Reference(id))
                                    .map_err(|_| "foreach slot")?;
                            }
                            let bound = V::Array(items);
                            self.assign(f, &h[..j], bound.share())?;
                            self.cursor(bound, false)?
                        } else {
                            self.cursor(src, false)?
                        };
                        while let Some(pair) = self.pull(&mut cursor, None)? {
                            self.bind_iteration(f, &h[j + 1..], pair)?;
                            match self.block(f, body)? {
                                Flow::Break => break,
                                v @ Flow::Return(_) => return Ok(v),
                                _ => {}
                            }
                        }
                    } else {
                        while yes(&self.eval(f, h)?)? {
                            match self.block(f, body)? {
                                Flow::Break => break,
                                v @ Flow::Return(_) => return Ok(v),
                                _ => {}
                            }
                        }
                    }
                    *i += end;
                    continue;
                }
                _ => {}
            }
            let n = seek(a, ";")?;
            let stmt = &a[..n];
            let body = &stmt[1..];
            match s(stmt, 0) {
                "const" => {
                    for part in parts(body) {
                        if s(part, 1) != "=" {
                            return Err("constant declaration".into());
                        }
                        let value = self.eval(f, &part[2..])?;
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
                "namespace" => {
                    f.ctx.ns = spelling(body);
                    f.ctx.aliases = Imports::default();
                    f.ctx.imported_functions = Imports::default();
                }
                "use" => {
                    for item in parts(body) {
                        if s(item, 0) == "const" {
                            continue;
                        }
                        let functions = s(body, 0) == "function";
                        let item = if s(item, 0) == "function" {
                            &item[1..]
                        } else {
                            item
                        };
                        let len = seek(item, "as").unwrap_or(item.len());
                        let target = spelling(&item[..len]).trim_start_matches('\\').to_owned();
                        let alias = if len < item.len() {
                            s(item, len + 1)
                        } else {
                            target.rsplit('\\').next().ok_or("alias")?
                        }
                        .to_ascii_lowercase();
                        if functions {
                            f.ctx.imported_functions.insert(alias, target);
                        } else {
                            f.ctx.aliases.insert(alias, target);
                        }
                    }
                }
                "declare" if s(body, 0) == "(" && s(body[0].body(), 0) == "strict_types" => {}
                "return" => {
                    return Ok(Flow::Return(if body.is_empty() {
                        V::Null
                    } else {
                        self.eval(f, body)?
                    }))
                }
                "continue" => return Ok(Flow::Continue),
                "break" => return Ok(Flow::Break),
                "echo" | "print" => {
                    for seg in parts(body) {
                        let mut val = self.eval(f, seg)?;
                        if matches!(val, V::Object(_)) {
                            val = self.dispatch(f, &val, "__toString", vec![])?;
                        }
                        if let V::Bytes(b) = val {
                            crate::memory::reserve(&mut self.output, b.len(), OUTPUT_LIMIT)
                                .map_err(|_| "output limit")?;
                            self.output.extend(b.as_bytes());
                            continue;
                        }
                        let msg = string(&val)?;
                        crate::memory::reserve(&mut self.output, msg.len(), OUTPUT_LIMIT)
                            .map_err(|_| "output limit")?;
                        self.output.extend(msg.as_bytes());
                    }
                }
                "unset" if s(body, 0) == "(" => {
                    for dest in parts(body[0].body()) {
                        self.assign(f, dest, V::Undefined)?
                    }
                }
                "throw" => {
                    let value = self.eval(f, body)?;
                    let name = self.object_class(&value)?;
                    if !self.is_a(&name, "Throwable") {
                        return Err("invalid throwable".into());
                    }
                    self.thrown = Some(value);
                    return Err(format!("uncaught {name}"));
                }
                _ => {
                    self.eval(f, stmt)?;
                }
            }
            *i += n + 1;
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
