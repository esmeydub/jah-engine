//! A bounded read pass validates the payload before allocating objects or
//! invoking user callbacks. Keys do not consume reference-table indices.
use super::*;
use crate::ini::Settings;

struct Entry {
    key: Key,
    value: usize,
    offset: usize,
}

enum Item<'a> {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Bytes(&'a [u8]),
    Array(Vec<Entry>),
    Object(&'a str, Vec<Entry>),
    LegacyObject(&'a str, &'a [u8]),
    Enum(&'a str),
    Link { index: usize, alias: bool },
}

struct Parser<'a> {
    input: &'a [u8],
    at: usize,
    items: Vec<Item<'a>>,
    aliases: HashSet<usize>,
}

impl<'a> Parser<'a> {
    fn expect(&mut self, bytes: &[u8]) -> Option<()> {
        if !self.input.get(self.at..)?.starts_with(bytes) {
            return None;
        }
        self.at += bytes.len();
        Some(())
    }
    fn through(&mut self, delimiter: u8) -> Option<&'a [u8]> {
        let start = self.at;
        let n = self
            .input
            .get(start..)?
            .iter()
            .position(|value| *value == delimiter)?;
        self.at += n + 1;
        self.input.get(start..start + n)
    }
    fn number<T: std::str::FromStr>(&mut self, delimiter: u8) -> Option<T> {
        std::str::from_utf8(self.through(delimiter)?)
            .ok()?
            .parse()
            .ok()
    }
    fn bytes(&mut self, tail: &[u8]) -> Option<&'a [u8]> {
        let len = self.number::<usize>(b':')?;
        self.expect(b"\"")?;
        let end = self.at.checked_add(len)?;
        let bytes = self.input.get(self.at..end)?;
        self.at = end;
        self.expect(tail)?;
        Some(bytes)
    }
    fn pair_list(&mut self, depth: usize) -> Option<Vec<Entry>> {
        let len = self.number::<usize>(b':')?;
        self.expect(b"{")?;
        if len > 16384 || len > self.input.len().saturating_sub(self.at) / 4 {
            return None;
        }
        let mut pairs = Vec::new();
        pairs.try_reserve_exact(len).ok()?;
        for _ in 0..len {
            let key = if self.expect(b"i:").is_some() {
                Key::int(self.number(b';')?)
            } else {
                self.expect(b"s:")?;
                Key::bytes(self.bytes(b"\";")?)
            };
            let offset = self.at;
            let value = self.item(depth + 1)?;
            pairs.push(Entry { key, value, offset });
        }
        self.expect(b"}")?;
        Some(pairs)
    }
    fn item(&mut self, depth: usize) -> Option<usize> {
        if depth > 64 || self.items.len() >= 65536 {
            return None;
        }
        let kind = *self.input.get(self.at)?;
        if kind == b'R' {
            self.expect(b"R:")?;
            let target = self.number::<usize>(b';')?.checked_sub(1)?;
            if target >= self.items.len() {
                return None;
            }
            self.aliases.insert(target);
            // R refers to an existing slot without allocating a numbered slot.
            return Some(target | (1usize << (usize::BITS - 1)));
        }
        let index = self.items.len();
        self.items.push(Item::Null);
        if kind == b'N' {
            self.expect(b"N;")?;
            return Some(index);
        }
        self.at += 1;
        self.expect(b":")?;
        let item = match kind {
            b'b' => match self.through(b';')? {
                b"0" => Item::Bool(false),
                b"1" => Item::Bool(true),
                _ => return None,
            },
            b'i' => Item::Int(self.number(b';')?),
            b'd' => Item::Float(match self.through(b';')? {
                b"INF" => f64::INFINITY,
                b"-INF" => f64::NEG_INFINITY,
                b"NAN" => f64::NAN,
                value => std::str::from_utf8(value).ok()?.parse().ok()?,
            }),
            b's' => Item::Bytes(self.bytes(b"\";")?),
            b'a' => Item::Array(self.pair_list(depth)?),
            b'O' => {
                let name = std::str::from_utf8(self.bytes(b"\":")?).ok()?;
                if !valid_class_name(name) {
                    return None;
                }
                Item::Object(name, self.pair_list(depth)?)
            }
            b'C' => {
                let class = std::str::from_utf8(self.bytes(b"\":")?).ok()?;
                if !valid_class_name(class) {
                    return None;
                }
                let size = self.number::<usize>(b':')?;
                self.expect(b"{")?;
                let end = self.at.checked_add(size)?;
                let content = self.input.get(self.at..end)?;
                self.at = end;
                self.expect(b"}")?;
                Item::LegacyObject(class, content)
            }
            b'E' => Item::Enum(std::str::from_utf8(self.bytes(b"\";")?).ok()?),
            b'r' => {
                let target = self.number::<usize>(b';')?.checked_sub(1)?;
                if target >= index {
                    return None;
                }
                Item::Link {
                    index: target,
                    alias: false,
                }
            }
            _ => return None,
        };
        self.items[index] = item;
        Some(index)
    }
}

fn valid_class_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'\\') || c >= 128)
}

enum Allowed {
    All,
    None,
    Only(HashSet<String>),
}

impl Allowed {
    fn new(options: &[V]) -> R<Self> {
        if let Some(value) = options.get(1) {
            let V::Array(options) = value else {
                return Err("unserialize options must be an array".into());
            };
            return match options.get(&Key::bytes(b"allowed_classes")) {
                None | Some(V::Bool(true)) => Ok(Self::All),
                Some(V::Bool(false)) => Ok(Self::None),
                Some(V::Array(array)) => {
                    let values = (0..array.len())
                        .map(|i| {
                            let (_, value) = array.entry(i).ok_or("allowed class entry")?;
                            Ok(string(value)?.to_ascii_lowercase())
                        })
                        .collect::<R<HashSet<_>>>()?;
                    Ok(Self::Only(values))
                }
                _ => Err("invalid allowed_classes".into()),
            };
        }
        Ok(Self::All)
    }
    fn allows(&self, name: &str) -> bool {
        match self {
            Self::All => true,
            Self::None => false,
            Self::Only(names) => names.contains(&name.to_ascii_lowercase()),
        }
    }
}

struct Decoder<'a> {
    input: Vec<Item<'a>>,
    cells: Map<usize, ReferenceId>,
    built: Vec<Option<V>>,
    allowed: Allowed,
    callbacks: Vec<(ObjectId, String, Rc<Function>, Vec<V>)>,
    error_offset: Option<usize>,
}

impl Decoder<'_> {
    fn value(&mut self, request: &mut Request, slot: usize) -> R<V> {
        let id = slot & !(1usize << (usize::BITS - 1));
        if let Some(value) = self.built.get(id).and_then(Option::as_ref) {
            return Ok(value.share());
        }
        if id != slot {
            return Ok(V::Reference(
                *self.cells.get(&id).ok_or("invalid serialized alias")?,
            ));
        }
        let item = std::mem::replace(
            self.input
                .get_mut(id)
                .ok_or("invalid serialization entry")?,
            Item::Null,
        );
        request.work = request
            .work
            .checked_sub(1)
            .ok_or("deserialization work limit")?;
        let value = match item {
            Item::Null => V::Null,
            Item::Bool(value) => V::Bool(value),
            Item::Int(value) => V::Int(value),
            Item::Float(value) => V::Float(value),
            Item::Bytes(value) => V::Bytes(
                ByteString::from_bytes(value, OUTPUT_LIMIT).map_err(|_| "serialized bytes")?,
            ),
            Item::Array(pairs) => {
                let mut out = request.array();
                for Entry { key, value: child, .. } in pairs {
                    let value = self.value(request, child)?;
                    out.set(key, value).map_err(|_| "serialized array")?;
                }
                V::Array(out)
            }
            Item::Object(class, pairs) => self.object(request, id, class, pairs)?,
            Item::LegacyObject(class, content) => self.legacy_object(request, id, class, content)?,
            Item::Enum(symbol) => {
                let (class, name) = symbol
                    .rsplit_once(':')
                    .ok_or_else(|| format!("Invalid enum name '{symbol}' (missing colon)"))?;
                request.ensure(class)?;
                let decl = request
                    .classes
                    .get(&class.to_ascii_lowercase())
                    .ok_or("unknown enum")?;
                if decl.kind != "enum" {
                    return Err(format!("Class '{class}' is not an enum"));
                }
                if !decl.cases.iter().any(|case| case == name) {
                    return Err(if decl.constants.contains_key(name) {
                        format!("{class}::{name} is not an enum case")
                    } else {
                        format!("Undefined constant {class}::{name}")
                    });
                }
                request.class_constant_value(class, name)?
            }
            Item::Link { index, alias } => {
                let value = self.value(request, index)?;
                if alias {
                    value
                } else {
                    let value = request.dynamic_return(value)?;
                    if !matches!(value, V::Object(_)) {
                        return Err("serialized object reference is not an object".into());
                    }
                    value
                }
            }
        };
        let value = if let Some(cell) = self.cells.get(&id) {
            request
                .heap
                .assign_reference(*cell, &value)
                .map_err(|_| "serialized alias value")?;
            V::Reference(*cell)
        } else {
            value
        };
        self.built[id] = Some(value.share());
        Ok(value)
    }

    fn legacy_object(
        &mut self,
        request: &mut Request,
        slot: usize,
        class: &str,
        content: &[u8],
    ) -> R<V> {
        if self.allowed.allows(class) {
            request.validate_serialized_class(class)?;
            request.autoload(class)?;
            if request.is_a(class, "Serializable") && request.lookup_declared_type(class).is_some_and(|decl| decl.kind == "class" && !decl.is_abstract) {
                if let Some(callback) = request.method(class, "unserialize") {
                    let id = request.reflect(class, &[])?;
                    self.built[slot] = Some(V::Object(id));
                    request.init_fields(id, class)?;
                    let argument = V::Bytes(ByteString::from_bytes(content, OUTPUT_LIMIT)
                        .map_err(|_| "custom serialized bytes")?);
                    self.callbacks.push((id, class.into(), callback, vec![argument]));
                    return Ok(V::Object(id));
                }
            }
        }
        let target = if self.allowed.allows(class) && request.known(class) {
            class
        } else {
            "__PHP_Incomplete_Class"
        };
        let (frame, line) = request.call_trace.diagnostic_origin();
        request.unit_warning(&frame, Some(line), &format!("Class {target} has no unserializer"))?;
        let fields = if target == "__PHP_Incomplete_Class" {
            vec![("__PHP_Incomplete_Class_Name", text(class)?)]
        } else {
            Vec::new()
        };
        let id = request.reflect(target, &fields)?;
        self.built[slot] = Some(V::Object(id));
        Ok(V::Object(id))
    }

    fn object(
        &mut self,
        request: &mut Request,
        slot: usize,
        class: &str,
        pairs: Vec<Entry>,
    ) -> R<V> {
        if self.allowed.allows(class) {
            request.validate_serialized_class(class)?;
            request.autoload(class)?;
        }
        let object_storage = self.allowed.allows(class) && class.eq_ignore_ascii_case("SplObjectStorage");
        let complete = self.allowed.allows(class)
            && (object_storage || class.eq_ignore_ascii_case("stdClass")
                || request
                    .classes
                    .get(&class.to_ascii_lowercase())
                    .is_some_and(|decl| decl.kind == "class" && !decl.is_abstract));
        let name = if object_storage {
            "SplObjectStorage"
        } else if complete {
            class
        } else {
            "__PHP_Incomplete_Class"
        };
        let id = request.reflect(name, &[])?;
        self.built[slot] = Some(V::Object(id));
        if !complete {
            request
                .heap
                .set_property(id, &bytes("__PHP_Incomplete_Class_Name")?, &text(class)?)
                .map_err(|_| "incomplete class")?;
        }
        if complete {
            request.init_fields(id, class)?;
        }
        let hydrate = complete
            .then(|| request.method(class, "__unserialize"))
            .flatten();
        let mut arguments = request.array();
        for Entry { key, value: item, offset } in pairs {
            let value = self.value(request, item)?;
            if object_storage || hydrate.is_some() {
                arguments
                    .set(key, value)
                    .map_err(|_| "deserialize arguments")?;
                continue;
            }
            let raw = key.as_bytes().ok_or("serialized property name")?;
            let raw = if complete && raw.first() == Some(&0) {
                raw.rsplit(|b| *b == 0).next().ok_or("mangled property")?
            } else {
                raw
            };
            if complete {
                let field = std::str::from_utf8(raw).map_err(|_| "serialized field name")?;
                if let Err(error) = request.hydrate_property(id, class, field, value) {
                    self.error_offset = Some(offset);
                    return Err(error);
                }
            } else {
                let name = ByteString::from_bytes(raw, OUTPUT_LIMIT).map_err(|_| "serialized property")?;
                if let V::Reference(cell) = value {
                    request.heap.bind_property(id, &name, cell).map_err(|_| "serialized property alias")?;
                } else {
                    request.heap.set_property(id, &name, &value).map_err(|_| "serialized property")?;
                }
            }
        }
        if object_storage {
            request.hydrate_object_storage(id, arguments)?;
        } else if let Some(callback) = hydrate {
            self.callbacks
                .push((id, class.into(), callback, vec![V::Array(arguments)]));
        } else if complete {
            if let Some(callback) = request.method(class, "__wakeup") {
                self.callbacks.push((id, class.into(), callback, vec![]));
            }
        }
        Ok(V::Object(id))
    }
}

impl Request {
    fn validate_serialized_class(&mut self, class: &str) -> R<()> {
        if let Some(class) = super::prohibited_serialized_class(class) {
            return self.native_exception("Exception", format!("Unserialization of '{class}' is not allowed"));
        }
        Ok(())
    }

    fn hydrate_property(&mut self, object: ObjectId, class: &str, field: &str, value: V) -> R<()> {
        if let Some(owner) = self.reflected_property_owner(class, field) {
            if !owner.fields.contains_key(field) && owner.hooks.keys().any(|(name, _)| name == field) {
                return Err(format!("Cannot unserialize value for virtual property {}::${field}", owner.declared));
            }
        } else if self.lookup_declared_type(class).is_some_and(|owner| owner.readonly_class) {
            return self.raise_error(format!("Cannot create dynamic property {class}::${field}"));
        }
        if let V::Reference(cell) = value {
            self.bind_tracked_property(object, field, cell)
        } else {
            let value = self.checked_field_value(object, field, value)?;
            self.heap.set_property(object, &bytes(field)?, &value).map_err(|_| "serialized property".into())
        }
    }

    pub(in crate::execution::units) fn unserialize_value(
        &mut self,
        frame: &Frame,
        args: &[V],
        line: Option<u32>,
    ) -> R<V> {
        let Some(V::Bytes(value)) = args.first() else {
            return Err("unserialize requires a string".into());
        };
        let data = value.as_bytes();
        if data.is_empty() {
            return Ok(V::Bool(false));
        }
        let allowed = Allowed::new(args)?;
        let mut parser = Parser {
            input: data,
            at: 0,
            items: Vec::new(),
            aliases: HashSet::new(),
        };
        let Some(top) = parser.item(0) else {
            self.unserialize_warning(
                frame,
                line,
                &format!("Error at offset {} of {} bytes", parser.at, data.len()),
            )?;
            return Ok(V::Bool(false));
        };
        if parser.at < data.len() {
            self.unserialize_warning(
                frame,
                line,
                &format!(
                    "Extra data starting at offset {} of {} bytes",
                    parser.at,
                    data.len()
                ),
            )?;
        }
        let mut cells = Map::new();
        for id in parser.aliases {
            cells.insert(
                id,
                self.heap
                    .reference_for(&V::Null)
                    .map_err(|_| "serialization reference capacity")?,
            );
        }
        let mut decoder = Decoder {
            built: (0..parser.items.len()).map(|_| None).collect(),
            input: parser.items,
            allowed,
            cells,
            callbacks: Vec::new(),
            error_offset: None,
        };
        let result = match decoder.value(self, top) {
            Ok(value) => value,
            Err(message) if self.thrown.is_none() => {
                self.unserialize_warning(frame, line, &message)?;
                let offset = if message.starts_with("Invalid enum name ")
                    || message.ends_with(" is not an enum")
                {
                    0
                } else {
                    decoder.error_offset.unwrap_or(parser.at)
                };
                self.unserialize_warning(
                    frame,
                    line,
                    &format!("Error at offset {} of {} bytes", offset, data.len()),
                )?;
                return Ok(V::Bool(false));
            }
            Err(error) => return Err(error),
        };
        for (id, class, callback, args) in decoder.callbacks {
            self.call(callback, &class, Some(id), args)?;
        }
        self.dynamic_return(result)
    }
    fn unserialize_warning(&mut self, frame: &Frame, line: Option<u32>, message: &str) -> R<()> {
        if let Some(line) =
            line.filter(|_| frame.suppression == 0 && self.settings.displays(Settings::E_WARNING))
        {
            super::super::super::diagnostics::render_at(
                &mut self.output,
                OUTPUT_LIMIT,
                frame.ctx.file.as_os_str().as_encoded_bytes(),
                line,
                b"\nWarning: unserialize(): ",
                &[message.as_bytes()],
            )
            .map_err(|_| "unserialize warning limit")?;
        }
        Ok(())
    }
}
