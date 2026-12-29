//! PHP's binary-safe serialization format. Object payloads use the same field
//! access and constructor-free allocation as reflection.
use super::*;
use crate::ReferenceId;
mod input;
mod legacy;
mod object_storage;

const NON_SERIALIZABLE: &[&str] = &[
    "Closure", "Generator", "WeakReference", "WeakMap", "Fiber", "SensitiveParameterValue",
];

fn prohibited_serialized_class(class: &str) -> Option<&'static str> {
    NON_SERIALIZABLE.iter().copied().find(|name| class.eq_ignore_ascii_case(name))
}

struct Encoder {
    output: Vec<u8>,
    objects: Map<ObjectId, usize>,
    references: Map<ReferenceId, usize>,
    next: usize,
}

impl Encoder {
    fn write(&mut self, bytes: &[u8]) -> R<()> {
        crate::memory::reserve(&mut self.output, bytes.len(), OUTPUT_LIMIT)
            .map_err(|_| "serialization output limit")?;
        self.output.extend_from_slice(bytes);
        Ok(())
    }
    fn number(&mut self, head: &str, number: impl std::fmt::Display, end: &[u8]) -> R<()> {
        self.write(head.as_bytes())?;
        self.write(number.to_string().as_bytes())?;
        self.write(end)
    }
    fn string(&mut self, tag: &str, value: &[u8], tail: &[u8]) -> R<()> {
        self.number(tag, value.len(), b":\"")?;
        self.write(value)?;
        self.write(tail)
    }
    fn pairs(&mut self, request: &mut Request, array: &PhpArray, depth: usize) -> R<()> {
        for index in 0..array.len() {
            let (key, value) = array.entry(index).ok_or("serialization entry")?;
            if let Some(number) = key.as_int() {
                self.number("i:", number, b";")?;
            } else {
                self.string("s:", key.as_bytes().ok_or("serialization key")?, b"\";")?;
            }
            self.value(request, value, depth + 1)?;
        }
        self.write(b"}")
    }
    fn value(&mut self, request: &mut Request, value: &V, depth: usize) -> R<()> {
        if depth > 64 {
            return Err("serialization depth limit".into());
        }
        request.work = request
            .work
            .checked_sub(1)
            .ok_or("serialization work limit")?;
        let index = self.next;
        self.next += 1;
        let mut snapshot;
        let value = match value {
            V::Reference(id) => {
                if let Some(previous) = self.references.get(id).copied() {
                    self.next -= 1;
                    return self.number("R:", previous, b";");
                }
                self.references.insert(*id, index);
                snapshot = request
                    .heap
                    .dereference(value)
                    .map_err(|_| "serialization reference")?
                    .share();
                &mut snapshot
            }
            other => other,
        };
        match value {
            V::Null | V::Undefined => self.write(b"N;"),
            V::Bool(value) => self.write(if *value { b"b:1;" } else { b"b:0;" }),
            V::Int(value) => self.number("i:", value, b";"),
            V::Float(value) => {
                let number = if value.is_nan() {
                    "NAN".into()
                } else if *value == f64::INFINITY {
                    "INF".into()
                } else if *value == f64::NEG_INFINITY {
                    "-INF".into()
                } else {
                    value.to_string()
                };
                self.number("d:", number, b";")
            }
            V::Bytes(value) => self.string("s:", value.as_bytes(), b"\";"),
            V::Array(array) => {
                self.number("a:", array.len(), b":{")?;
                self.pairs(request, array, depth)
            }
            V::Object(id) => self.object(request, *id, index, depth),
            _ => Err("unsupported serialized value".into()),
        }
    }
    fn object(&mut self, request: &mut Request, id: ObjectId, index: usize, depth: usize) -> R<()> {
        if let Some(previous) = self.objects.get(&id).copied() {
            return self.number("r:", previous, b";");
        }
        let class = request.object_class(&V::Object(id))?;
        if prohibited_serialized_class(&class).is_some() || anonymous_classes::display(&class).is_some()
        {
            return request.native_exception(
                "Exception",
                format!("Serialization of '{class}' is not allowed"),
            );
        }
        self.objects.insert(id, index);
        if request.is_a(&class, "UnitEnum") {
            let value = request
                .heap
                .property(id, b"name")
                .map_err(|_| "enum name")?
                .ok_or("enum case")?;
            return self.string(
                "E:",
                format!("{class}:{}", string(value)?).as_bytes(),
                b"\";",
            );
        }
        if request.method(&class, "__serialize").is_none() && request.is_a(&class, "Serializable") {
            let real = request.initialize_lazy(id)?;
            let result = request.dispatch(&Frame::default(), &V::Object(real), "serialize", vec![])?;
            return match result {
                V::Null => {
                    self.objects.remove(&id);
                    self.write(b"N;")
                },
                V::Bytes(bytes) => {
                    self.string("C:", class.as_bytes(), b"\":")?;
                    self.number("", bytes.len(), b":{")?;
                    self.write(bytes.as_bytes())?;
                    self.write(b"}")
                }
                _ => request.native_exception("Exception", format!("{class}::serialize() must return a string or NULL")),
            };
        }
        let mut fields = if let Some(method) = request.method(&class, "__serialize") {
            let result = request.call(method, &class, Some(id), vec![])?;
            let V::Array(fields) = result else {
                return request.native_exception(
                    "TypeError",
                    format!("{class}::__serialize() must return an array"),
                );
            };
            fields
        } else if class.eq_ignore_ascii_case("SplObjectStorage") {
            object_storage::encode(request, id)?
        } else {
            let real = if request.lazy_serialize_skip(id) {
                id
            } else {
                request.initialize_lazy(id)?
            };
            let mut fields = request.raw_object_array(real)?;
            if let Some(method) = request.method(&class, "__sleep") {
                let names = request.call(method, &class, Some(real), vec![])?;
                let mut selected = request.array();
                for (_, name) in values(&names)? {
                    let field = string(&name)?;
                    let private = format!("\0{class}\0{field}");
                    let protected = format!("\0*\0{field}");
                    let candidates = [field.as_bytes(), private.as_bytes(), protected.as_bytes()];
                    if let Some((key, value)) = candidates.into_iter().find_map(|key| {
                        let key = Key::bytes(key);
                        fields.get(&key).map(|value| (key, value.share()))
                    }) {
                        selected
                            .set(key, value)
                            .map_err(|_| "serialized field limit")?;
                    };
                }
                fields = selected;
            }
            fields
        };
        let mut class = class;
        if class == "__PHP_Incomplete_Class" {
            let key = Key::bytes(b"__PHP_Incomplete_Class_Name");
            class = fields
                .get(&key)
                .map(string)
                .transpose()?
                .ok_or("incomplete class name")?;
            fields
                .remove(&key)
                .map_err(|_| "serialized class metadata")?;
        }
        self.string("O:", class.as_bytes(), b"\":")?;
        self.number("", fields.len(), b":{")?;
        self.pairs(request, &fields, depth)
    }
}

impl Request {
    pub(super) fn raw_object_array(&mut self, id: ObjectId) -> R<PhpArray> {
        use super::super::var_dump::RuntimeNames;
        let names = Names(
            &self.objects,
            &self.classes,
            &self.object_maps,
            &self.lazy_objects,
            &self.array_objects,
            &self.streams,
        );
        let mut out = self.array();
        for (key, value) in self
            .heap
            .comparison_fields(id)
            .map_err(|_| "object fields")?
            .1
        {
            if matches!(value, V::Undefined) {
                continue;
            }
            let field = std::str::from_utf8(key.as_bytes()).map_err(|_| "field encoding")?;
            let mapped = match names.field_owner(id, key.as_bytes()) {
                Some((owner, "private")) => format!("\0{owner}\0{field}"),
                Some((_, "protected")) => format!("\0*\0{field}"),
                _ => field.to_owned(),
            };
            out.set(Key::bytes(mapped.as_bytes()), value.share())
                .map_err(|_| "object field limit")?;
        }
        Ok(out)
    }

    pub(super) fn serialization_builtin(
        &mut self, frame: &Frame, name: &str, args: &[V], line: Option<u32>,
    ) -> R<V> {
        let mut scope = Context::default();
        scope.function = name.into();
        let previous = self.call_trace.site;
        self.call_trace.enter(&scope, None, args.iter().map(V::share).collect())?;
        let result = if name == "serialize" {
            match args.first() {
                Some(value) => self.serialize_value(value),
                None => self.native_exception("ArgumentCountError", "serialize() expects exactly 1 argument, 0 given".into()),
            }
        } else {
            self.unserialize_value(frame, args, line)
        };
        self.call_trace.leave();
        self.call_trace.site = previous;
        result
    }

    fn serialize_value(&mut self, value: &V) -> R<V> {
        let mut encoder = Encoder {
            output: Vec::new(),
            objects: Map::new(),
            references: Map::new(),
            next: 1,
        };
        encoder.value(self, value, 0)?;
        Ok(V::Bytes(
            ByteString::from_bytes(&encoder.output, OUTPUT_LIMIT)
                .map_err(|_| "serialization output limit")?,
        ))
    }
}
