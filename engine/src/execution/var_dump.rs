//! Bounded, read-only PHP dump traversal.
use super::{append_integer, append_output, float_text::FloatText, trace, Class, Error, Heap, Value};
use crate::{lifecycle::ObjectId, PhpArray};
use crate::array::MAX_ARRAY_DEPTH;

const INDENT: [u8; MAX_ARRAY_DEPTH * 2] = [b' '; MAX_ARRAY_DEPTH * 2];

fn append_size(output: &mut Vec<u8>, size: usize, limit: usize) -> Result<(), Error> {
    let size = i64::try_from(size).map_err(|_| Error::ResourceLimit)?;
    append_integer(output, size, limit)
}

fn indent(output: &mut Vec<u8>, depth: usize, limit: usize) -> Result<(), Error> {
    let spaces = INDENT.get(..depth * 2).ok_or(Error::ResourceLimit)?;
    append_output(output, spaces, limit)
}

#[derive(Clone, Copy)]
enum Ancestor<'a> {
    Array(&'a PhpArray),
    Object(ObjectId),
}

impl Ancestor<'_> {
    fn same(self, other: Self) -> bool {
        match (self, other) {
            (Self::Array(left), Self::Array(right)) => left.shares_storage(right),
            (Self::Object(left), Self::Object(right)) => left == right,
            _ => false,
        }
    }
}

pub(super) trait RuntimeNames {
    fn resource(&self, _id: ObjectId) -> Option<(i64,bool)> { None }
    fn lazy_label(&self, id: ObjectId) -> Option<&[u8]>;
    fn array_object_storage(&self, id: ObjectId) -> Option<&Value>;
    fn lazy_instance(&self, id: ObjectId) -> Option<&Value>;
    fn field_type(&self, id: ObjectId, key: &[u8]) -> Option<&str>;
    fn ordered_fields<'a>(&'a self, _id: ObjectId, _fields: &'a [(crate::ByteString, Value)])
        -> Option<Vec<(&'a [u8], &'a Value)>> { None }
    fn is_enum(&self,id:ObjectId)->bool;
    fn map_entries(&self,id:ObjectId)->Option<Vec<(&Value,&Value)>>;
    fn class_name(&self, id: ObjectId) -> Option<&str>;
    fn field_owner(&self, id: ObjectId, key: &[u8]) -> Option<(&str, &str)>;
}
pub(super) fn append_runtime(visible:&std::collections::HashMap<crate::ReferenceId,u8>, output: &mut Vec<u8>, value: &Value, limit: usize,
    heap: &Heap, names: &dyn RuntimeNames, debug: Option<(ObjectId, &PhpArray)>, native_views: &std::collections::HashMap<ObjectId, PhpArray>) -> Result<(), Error> {
    Dump { visible:Some(visible), heap, names:Some(names), debug, native_views:Some(native_views), source:None,layout:None, classes:&[], limit, path: [None; MAX_ARRAY_DEPTH + 1] }.value(output,value,0)
}
struct Dump<'a> {
    debug: Option<(ObjectId, &'a PhpArray)>,
    native_views: Option<&'a std::collections::HashMap<ObjectId, PhpArray>>,
    visible: Option<&'a std::collections::HashMap<crate::ReferenceId,u8>>,
    names: Option<&'a dyn RuntimeNames>,
    source: Option<trace::Source<'a>>,
    heap: &'a Heap,
    layout: Option<&'a trace::Layout>,
    classes: &'a [Class],
    limit: usize,
    path: [Option<Ancestor<'a>>; MAX_ARRAY_DEPTH + 1],
}

pub(super) fn append(
    output: &mut Vec<u8>, value: &Value, limit: usize,
    heap: &Heap, source: Option<trace::Source<'_>>, classes: &[Class],
) -> Result<(), Error> {
    Dump { visible:None, debug:None, native_views:None, names:None, heap, source,layout:source.map(|s|s.layout), classes, limit, path: [None; MAX_ARRAY_DEPTH + 1] }.value(output, value, 0)
}

impl<'a> Dump<'a> {
    fn value(&mut self, output: &mut Vec<u8>, input: &'a Value, depth: usize) -> Result<(), Error> {
        self.value_with_copy(output, input, depth, false)
    }

    fn value_with_copy(
        &mut self, output: &mut Vec<u8>, input: &'a Value, depth: usize, reference_copy: bool,
    ) -> Result<(), Error> {
        let heap = self.heap;
        let limit = self.limit;
        if depth > MAX_ARRAY_DEPTH { return Err(Error::ResourceLimit); }
        indent(output, depth, limit)?;
        let value = heap.dereference(input)?;
        let identity = match value {
            Value::Array(array) => Some(Ancestor::Array(array)),
            Value::Object(id) => Some(Ancestor::Object(*id)),
            _ => None,
        };
        if let Some(identity) = identity {
            if self.path[..depth].iter().flatten().any(|ancestor| ancestor.same(identity)) {
                return append_output(output, b"*RECURSION*\n", limit);
            }
        }
        self.path[depth] = identity;
        if let Value::Reference(id) = input {
            let direct = heap.direct_reference_links(*id)?.total();
            let elements = heap.tracked_table_element_links(*id)?;
            let aliases = self.visible.and_then(|m| m.get(id)).copied().unwrap_or(0);
            if reference_copy || (depth > 0 && (aliases >= 2 || (aliases > 0 && direct > 0))) || direct >= 2 || elements >= 2 || (direct != 0 && elements != 0) {
                append_output(output, b"&", limit)?;
            }
        }
        match value {
            Value::Null => append_output(output, b"NULL\n", limit),
            Value::Bool(true) => append_output(output, b"bool(true)\n", limit),
            Value::Bool(false) => append_output(output, b"bool(false)\n", limit),
            Value::Int(number) => {
                append_output(output, b"int(", limit)?;
                append_integer(output, *number, limit)?;
                append_output(output, b")\n", limit)
            }
            Value::Float(number) => {
                let text = FloatText::shortest(*number)?;
                append_output(output, b"float(", limit)?;
                append_output(output, text.bytes(), limit)?;
                append_output(output, b")\n", limit)
            }
            Value::Bytes(bytes) => {
                append_output(output, b"string(", limit)?;
                append_size(output, bytes.len(), limit)?;
                append_output(output, b") \"", limit)?;
                append_output(output, bytes.as_bytes(), limit)?;
                append_output(output, b"\"\n", limit)
            }
            Value::Array(array) => {
                append_output(output, b"array(", limit)?;
                append_size(output, array.len(), limit)?;
                append_output(output, b") {\n", limit)?;
                for index in 0..array.len() {
                    let (key, value) = array.entry(index).ok_or(Error::InvalidProgram)?;
                    indent(output, depth + 1, limit)?;
                    if let Some(number) = key.as_int() {
                        append_output(output, b"[", limit)?;
                        append_integer(output, number, limit)?;
                        append_output(output, b"]=>\n", limit)?;
                    } else {
                        let bytes = key.as_bytes().ok_or(Error::InvalidProgram)?;
                        append_output(output, b"[\"", limit)?;
                        append_output(output, bytes, limit)?;
                        append_output(output, b"\"]=>\n", limit)?;
                    }
                    self.value(output, value, depth + 1)?;
                }
                indent(output, depth, limit)?;
                append_output(output, b"}\n", limit)
            }
            Value::Object(id) => {
                if let Some((number,open)) = self.names.and_then(|names| names.resource(*id)) {
                    append_output(output,b"resource(",limit)?;
                    append_integer(output,number,limit)?;
                    return append_output(output,if open {b") of type (stream)\n"} else {b") of type (Unknown)\n"},limit);
                }
                if heap.throwable(*id)?.is_some() { return Err(Error::UnsupportedValue); }
                if let Some(function)=heap.closure_function(*id)?{
                    return self.closure(output,*id,function,depth);
                }
                let name = match self.names {
                    Some(table)=>table.class_name(*id).ok_or(Error::UnsupportedValue)?.as_bytes(),
                    None=>trace::object_name(heap, *id, self.layout, self.classes)?,
                };
                let (tag, fields) = heap.comparison_fields(*id)?;
                let descriptor=usize::from(tag).checked_sub(1).and_then(|index|self.layout.and_then(|l|l.authority.types.get(index)));
                if let Some(function)=self.layout.and_then(|l|l.generator(tag)){
                    append_output(output,b"object(Generator)#",limit)?;
                    append_size(output,heap.object_display_handle(*id)?,limit)?;
                    append_output(output,b" (1) {\n",limit)?;
                    indent(output,depth+1,limit)?;
                    append_output(output,b"[\"function\"]=>\n",limit)?;
                    indent(output,depth+1,limit)?;
                    append_output(output,b"string(",limit)?;
                    append_size(output,function.len(),limit)?;
                    append_output(output,b") \"",limit)?;
                    append_output(output,function.as_bytes(),limit)?;
                    append_output(output,b"\"\n",limit)?;
                    indent(output,depth,limit)?;
                    return append_output(output,b"}\n",limit)
                }
                if self.names.is_some_and(|n|n.is_enum(*id)) || tag>0 && tag<=64 && self.layout.is_some_and(|l| l.enum_mask & (1u64<<(tag-1)) != 0) {
                    let Some((_,Value::Bytes(case)))=fields.first() else{return Err(Error::InvalidProgram)};
                    append_output(output,b"enum(",limit)?;
                    append_output(output,name,limit)?;
                    append_output(output,b"::",limit)?;
                    append_output(output,case.as_bytes(),limit)?;
                    return append_output(output,b")\n",limit);
                }
                if let Some(label) = self.names.and_then(|n| n.lazy_label(*id)) {
                    append_output(output, label, limit)?;
                }
                append_output(output, b"object(", limit)?;
                append_output(output, name, limit)?;
                append_output(output, b")#", limit)?;
                append_size(output, heap.object_display_handle(*id)?, limit)?;
                if name==b"Fiber" && self.layout.is_some_and(|l|l.internal_class) {return append_output(output,b" (0) {\n}\n",limit);}
                append_output(output, b" (", limit)?;
                if let Some(entries) = self.debug.filter(|(object, _)| depth == 0 && object == id)
                    .map(|(_, fields)| fields).or_else(|| self.native_views.and_then(|views| views.get(id)))
                {
                    append_size(output, entries.len(), limit)?;
                    append_output(output, b") {\n", limit)?;
                    for index in 0..entries.len() {
                        let (key, value) = entries.entry(index).ok_or(Error::InvalidProgram)?;
                        indent(output, depth + 1, limit)?;
                        if let Some(integer) = key.as_int() {
                            append_output(output, b"[", limit)?;
                            append_integer(output, integer, limit)?;
                            append_output(output, b"]=>\n", limit)?;
                        } else {
                            append_output(output, b"[\"", limit)?;
                            let bytes = key.as_bytes().ok_or(Error::InvalidProgram)?;
                            let property = bytes.strip_prefix(b"\0")
                                .and_then(|rest| rest.iter().position(|&byte| byte == 0).map(|index| (&rest[..index], &rest[index + 1..])));
                            if let Some((owner, field)) = property {
                                append_output(output, field, limit)?;
                                if owner == b"*" {
                                    append_output(output, b"\":protected", limit)?;
                                } else {
                                    append_output(output, b"\":\"", limit)?;
                                    append_output(output, owner, limit)?;
                                    append_output(output, b"\":private", limit)?;
                                }
                                append_output(output, b"]=>\n", limit)?;
                            } else {
                                append_output(output, bytes, limit)?;
                                append_output(output, b"\"]=>\n", limit)?;
                            }
                        }
                        self.value(output, value, depth + 1)?;
                    }
                    indent(output, depth, limit)?;
                    return append_output(output, b"}\n", limit);
                }
                if let Some(instance) = self.names.and_then(|n| n.lazy_instance(*id)) {
                    append_output(output, b"1) {\n", limit)?;
                    indent(output, depth + 1, limit)?;
                    append_output(output, b"[\"instance\"]=>\n", limit)?;
                    self.value(output, instance, depth + 1)?;
                    indent(output, depth, limit)?;
                    return append_output(output, b"}\n", limit);
                }
                if let Some(entries)=self.names.and_then(|n|n.map_entries(*id)){
                    append_size(output,entries.len(),limit)?;
                    append_output(output,b") {\n",limit)?;
                    for(i,(key,value))in entries.into_iter().enumerate(){
                        indent(output,depth+1,limit)?;append_output(output,b"[",limit)?;
                        append_size(output,i,limit)?;append_output(output,b"]=>\n",limit)?;
                        indent(output,depth+1,limit)?;append_output(output,b"array(2) {\n",limit)?;
                        for(k,v) in [(b"key".as_slice(),key),(b"value".as_slice(),value)]{
                            indent(output,depth+2,limit)?;append_output(output,b"[\"",limit)?;
                            append_output(output,k,limit)?;append_output(output,b"\"]=>\n",limit)?;
                            if depth+2>MAX_ARRAY_DEPTH{return Err(Error::ResourceLimit)}
                            self.path[depth+1]=None;
                            self.value_with_copy(output, v, depth + 2, true)?;
                        }
                        indent(output,depth+1,limit)?;append_output(output,b"}\n",limit)?;
                    }
                    indent(output,depth,limit)?;return append_output(output,b"}\n",limit)
                }
                let array_storage = self.names.and_then(|n| n.array_object_storage(*id));
                append_size(output, fields.iter().filter(|(_,v)|!matches!(v,Value::Undefined)).count()
                    + usize::from(array_storage.is_some()), limit)?;
                append_output(output, b") {\n", limit)?;
                let ordered = self.names.and_then(|names| names.ordered_fields(*id, fields));
                let mut ordered_iter = ordered.as_deref().unwrap_or_default().iter().copied();
                let mut storage_iter = fields.iter().map(|(key, value)| (key.as_bytes(), value));
                let fields: &mut dyn Iterator<Item = (&[u8], &Value)> = if ordered.is_some() {
                    &mut ordered_iter
                } else {
                    &mut storage_iter
                };
                for (index,(key, field)) in fields.enumerate() {
                    if matches!(field, Value::Undefined)
                        && self.names.is_some_and(|n| n.field_type(*id, key).is_none())
                    {
                        continue;
                    }
                    use super::class_authority::Visibility;
                    let meta=descriptor.and_then(|d|d.fields.get(index));
                    indent(output, depth + 1, limit)?;
                    append_output(output, b"[\"", limit)?;
                    append_output(output, key, limit)?;
                    append_output(output, b"\"", limit)?;
                    if let Some((owner,visibility))=self.names.and_then(|n|n.field_owner(*id,key)) {
                        match visibility {
                            "private"=>{
                                append_output(output,b":\"",limit)?;
                                append_output(output,owner.as_bytes(),limit)?;
                                append_output(output,b"\":private",limit)?;
                            }
                            "protected"=>append_output(output,b":protected",limit)?,
                            _=>{}
                        }
                    }
                    match meta.map(|f|f.visibility) {
                        Some(Visibility::Private)=>{
                            let name=self.layout.and_then(|l|l.classes.get(meta.map_or(usize::MAX,|f|f.owner))).ok_or(Error::InvalidProgram)?;
                            append_output(output,b":\"",limit)?;append_output(output,name.as_bytes(),limit)?;append_output(output,b"\":private",limit)?;
                        },
                        Some(Visibility::Protected)=>append_output(output,b":protected",limit)?,
                        _=>{},
                    }
                    append_output(output, b"]=>\n", limit)?;
                    if matches!(field,Value::Undefined) {
                        let ty = meta.and_then(|f| f.contract).map(|ty| ty.name())
                            .or_else(|| self.names.and_then(|n| n.field_type(*id, key)).map(str::as_bytes))
                            .ok_or(Error::InvalidProgram)?;
                        indent(output,depth+1,limit)?;append_output(output,b"uninitialized(",limit)?;
                        append_output(output,ty,limit)?;append_output(output,b")\n",limit)?;
                    } else { self.value(output,field,depth+1)?; }
                }
                if let Some(storage) = array_storage {
                    indent(output, depth + 1, limit)?;
                    append_output(output, b"[\"storage\":\"ArrayObject\":private]=>\n", limit)?;
                    self.value(output, storage, depth + 1)?;
                }
                indent(output, depth, limit)?;
                append_output(output, b"}\n", limit)
            }
            _ => Err(Error::UnsupportedValue),
        }
    }
}

// print_r shares the bounded, borrowed traversal context and ancestor identities
// with var_dump. Formatting and return ownership are deliberately independent.
const PRINT_INDENT: [u8; MAX_ARRAY_DEPTH * 8 + 4] = [b' '; MAX_ARRAY_DEPTH * 8 + 4];

enum PrintSink<'a> {
    Output(&'a mut Vec<u8>, usize),
    Returned(crate::ByteString),
}

impl PrintSink<'_> {
    fn write(&mut self, bytes: &[u8], work: &mut usize) -> Result<(), Error> {
        *work = work.checked_sub(bytes.len()).ok_or(Error::ResourceLimit)?;
        match self {
            Self::Output(out, limit) => append_output(out, bytes, *limit),
            Self::Returned(out) => { out.append(bytes)?; Ok(()) },
        }
    }

    fn indentation(&mut self, depth: usize, extra: usize, work: &mut usize) -> Result<(), Error> {
        let spaces = depth.checked_mul(8).and_then(|n| n.checked_add(extra)).ok_or(Error::ResourceLimit)?;
        self.write(PRINT_INDENT.get(..spaces).ok_or(Error::ResourceLimit)?, work)
    }

    fn integer(&mut self, number: i64, work: &mut usize) -> Result<(), Error> {
        let mut buf = [0u8; 20];
        self.write(super::integer_bytes(number, &mut buf), work)
    }
}

pub(super) fn print_r(
    output: &mut Vec<u8>, value: &Value, wants_return: bool, output_limit: usize,
    string_limit: usize, heap: &Heap, source: Option<trace::Source<'_>>, classes: &[Class],
    work: &mut usize,
) -> Result<Value, Error> {
    print_with_names(output, value, wants_return, output_limit, string_limit, heap, source, classes, work, None)
}

pub(super) fn print_with_names(
    output: &mut Vec<u8>, value: &Value, wants_return: bool, output_limit: usize,
    string_limit: usize, heap: &Heap, source: Option<trace::Source<'_>>, classes: &[Class],
    work: &mut usize, names: Option<&dyn RuntimeNames>,
) -> Result<Value, Error> {
    let mut dump = Dump { visible:None, debug:None, native_views:None, names, source,heap, layout:source.map(|s|s.layout), classes, limit: output_limit, path: [None; MAX_ARRAY_DEPTH + 1] };
    if wants_return {
        let value = heap.dereference(value)?;
        // A scalar already has the exact PHP string-conversion contract;
        // the existing converter can share a matching immutable byte buffer.
        if super::scalar(value) {
            return super::scalar_cast::apply(super::CastKind::String, value, string_limit, work);
        }
        let mut sink = PrintSink::Returned(crate::ByteString::new(string_limit));
        dump.print_value(&mut sink, value, 0, work)?;
        let PrintSink::Returned(bytes) = sink else { return Err(Error::InvalidProgram); };
        return Ok(Value::Bytes(bytes));
    }
    // On engine resource/domain rejection no incomplete print_r result remains
    // in stdout. Previously completed output is retained.
    let start = output.len();
    let result = dump.print_value(&mut PrintSink::Output(output, output_limit), value, 0, work);
    if result.is_err() { output.truncate(start); }
    result?;
    Ok(Value::Bool(true))
}

impl<'a> Dump<'a> {
    fn print_enter(&mut self, sink: &mut PrintSink<'_>, identity: Ancestor<'a>, depth: usize,
        work: &mut usize) -> Result<bool, Error> {
        if self.path[..depth].iter().flatten().any(|ancestor| ancestor.same(identity)) {
            sink.write(b" *RECURSION*", work)?;
            return Ok(false);
        }
        self.path[depth] = Some(identity);
        sink.indentation(depth, 0, work)?;
        sink.write(b"(\n", work)?;
        Ok(true)
    }

    fn print_value(&mut self, sink: &mut PrintSink<'_>, input: &'a Value, depth: usize,
        work: &mut usize) -> Result<(), Error> {
        if depth > MAX_ARRAY_DEPTH { return Err(Error::ResourceLimit); }
        *work = work.checked_sub(depth + 1).ok_or(Error::ResourceLimit)?;
        let heap = self.heap;
        let value = heap.dereference(input)?;
        match value {
            Value::Null | Value::Bool(false) => Ok(()),
            Value::Bool(true) => sink.write(b"1", work),
            Value::Int(number) => sink.integer(*number, work),
            Value::Float(number) => sink.write(FloatText::new(*number)?.bytes(), work),
            Value::Bytes(bytes) => sink.write(bytes.as_bytes(), work),
            Value::Array(array) => {
                sink.write(b"Array\n", work)?;
                if !self.print_enter(sink, Ancestor::Array(array), depth, work)? { return Ok(()); }
                for index in 0..array.len() {
                    let (key, value) = array.entry(index).ok_or(Error::InvalidProgram)?;
                    sink.indentation(depth, 4, work)?;
                    sink.write(b"[", work)?;
                    if let Some(number) = key.as_int() { sink.integer(number, work)?; }
                    else { sink.write(key.as_bytes().ok_or(Error::InvalidProgram)?, work)?; }
                    sink.write(b"] => ", work)?;
                    self.print_value(sink, value, depth + 1, work)?;
                    sink.write(b"\n", work)?;
                }
                sink.indentation(depth, 0, work)?;
                sink.write(b")\n", work)
            },
            Value::Object(id) => {
                if let Some((number,_)) = self.names.and_then(|names| names.resource(*id)) {
                    sink.write(b"Resource id #",work)?;
                    return sink.integer(number,work);
                }
                if heap.throwable(*id)?.is_some(){return Err(Error::UnsupportedValue)}
                if let Some(function)=heap.closure_function(*id)?{
                    let source=self.source.filter(|s|!s.file.is_empty()).ok_or(Error::UnsupportedValue)?;
                    let body=source.layout.bodies.get(function).ok_or(Error::InvalidProgram)?;
                    let identity=body.closure_identity.as_ref().ok_or(Error::InvalidProgram)?;
                    let cap=heap.closure_captures(*id)?.ok_or(Error::InvalidProgram)?;
                    if !cap.is_empty(){return Err(Error::UnsupportedValue);}
                    let name=trace::closure_name(body,source,self.limit,work)?.ok_or(Error::InvalidProgram)?;
                    sink.write(b"Closure Object\n",work)?;
                    if !self.print_enter(sink,Ancestor::Object(*id),depth,work)?{return Ok(())}
                    for (k,v) in [(b"[name] => ".as_slice(),name.as_bytes()),(b"[file] => ",source.file)]{
                        sink.indentation(depth,4,work)?;
                        sink.write(k,work)?;sink.write(v,work)?;sink.write(b"\n",work)?;
                    }
                    sink.indentation(depth,4,work)?;
                    sink.write(b"[line] => ",work)?;
                    sink.integer(i64::from(*identity.lines.last().ok_or(Error::InvalidProgram)?),work)?;
                    sink.write(b"\n",work)?;
                    let params=&body.parameter_names;
                    if !params.is_empty(){
                        let required=params.len().saturating_sub(body.parameter_defaults.len()+usize::from(body.variadic));
                        sink.indentation(depth,4,work)?;
                        sink.write(b"[parameter] => Array\n",work)?;
                        sink.indentation(depth+1,0,work)?;
                        sink.write(b"(\n",work)?;
                        for (i,p) in params.iter().enumerate(){
                            sink.indentation(depth+1,4,work)?;
                            sink.write(b"[$",work)?;sink.write(p.as_bytes(),work)?;
                            sink.write(if i<required{b"] => <required>\n"}else{b"] => <optional>\n"},work)?;
                        }
                        sink.indentation(depth+1,0,work)?;
                        sink.write(b")\n\n",work)?;
                    }
                    sink.indentation(depth,0,work)?;
                    return sink.write(b")\n",work)
                }
                let name = match self.names {
                    Some(table) => table.class_name(*id).ok_or(Error::UnsupportedValue)?.as_bytes(),
                    None => trace::object_name(heap, *id, self.layout, self.classes)?,
                };
                sink.write(name, work)?;
                let (tag, fields) = heap.comparison_fields(*id)?;
                let label:&[u8]=if tag>0&&tag<=64&&self.layout.is_some_and(|l|l.enum_mask&(1u64<<(tag-1))!=0){
                    match fields.get(1).map(|f| &f.1){
                        None=>b" Enum\n",Some(Value::Int(_))=>b" Enum:int\n",Some(Value::Bytes(_))=>b" Enum:string\n",_=>return Err(Error::InvalidProgram)
                    }
                }else{b" Object\n"};
                sink.write(label, work)?;
                if !self.print_enter(sink, Ancestor::Object(*id), depth, work)? { return Ok(()); }
                let descriptor = usize::from(tag).checked_sub(1)
                    .and_then(|index| self.layout.and_then(|l| l.authority.types.get(index)));
                for (index, (key, field)) in fields.iter().enumerate() {
                    *work = work.checked_sub(1).ok_or(Error::ResourceLimit)?;
                    if matches!(field, Value::Undefined) { continue; }
                    sink.indentation(depth, 4, work)?;
                    sink.write(b"[", work)?;
                    sink.write(key.as_bytes(), work)?;
                    use super::class_authority::Visibility;
                    let meta = descriptor.and_then(|d| d.fields.get(index));
                    match meta.map(|f| f.visibility) {
                        Some(Visibility::Private) => {
                            let owner = self.layout.and_then(|l| l.classes.get(meta.map_or(usize::MAX, |f| f.owner)))
                                .ok_or(Error::InvalidProgram)?;
                            sink.write(b":", work)?;
                            sink.write(owner.as_bytes(), work)?;
                            sink.write(b":private", work)?;
                        },
                        Some(Visibility::Protected) => sink.write(b":protected", work)?,
                        _ => {},
                    }
                    sink.write(b"] => ", work)?;
                    self.print_value(sink, field, depth + 1, work)?;
                    sink.write(b"\n", work)?;
                }
                sink.indentation(depth, 0, work)?;
                sink.write(b")\n", work)
            },
            _ => Err(Error::UnsupportedValue),
        }
    }
}


pub(super) fn return_flag_error(name: &[u8], limit: usize, work: &mut usize) -> Result<crate::ByteString, Error> {
    let parts: &[&[u8]] = &[b"print_r(): Argument #2 ($return) must be of type bool, ", name, b" given"];
    let cost = parts.iter().try_fold(1usize, |n, part| n.checked_add(part.len()).ok_or(Error::ResourceLimit))?;
    *work = work.checked_sub(cost).ok_or(Error::ResourceLimit)?;
    Ok(crate::ByteString::from_slices(parts, limit, limit)?)
}

#[cfg(test)]
mod print_contracts {
    use super::*;

    #[test]
    fn cumulative_work_is_not_reset_by_each_call() {
        let heap = Heap::new(8, 4, 64);
        let mut output = Vec::new();
        let mut work = 7;
        let input = Value::Int(123);
        assert!(matches!(print_r(&mut output, &input, false, 64, 64, &heap, None, &[], &mut work), Ok(Value::Bool(true))));
        assert_eq!(work, 3);
        assert!(matches!(print_r(&mut output, &input, false, 64, 64, &heap, None, &[], &mut work), Err(Error::ResourceLimit)));
        assert_eq!(output, b"123");
    }

    #[test]
    fn returned_scalar_reuses_immutable_buffer() {
        let heap = Heap::new(8, 4, 64);
        let mut output = Vec::new();
        let mut work = 64;
        let bytes = crate::ByteString::from_bytes(b"abc", 64).unwrap();
        let input = Value::Bytes(bytes.share());
        let Value::Bytes(result) = print_r(&mut output, &input, true, 0, 64, &heap, None, &[], &mut work).unwrap() else { panic!("expected bytes"); };
        assert!(result.shares_storage(&bytes));
        assert!(output.is_empty());
        assert_eq!(work, 60);
    }
}

// A view belongs to the invocation, never to the object's property table.
// Seed the path with the receiver to detect a recursive edge in the view.
pub(super) fn debug_view(
    output: &mut Vec<u8>, id: ObjectId, view: Option<&PhpArray>, limit: usize,
    heap: &Heap, layout: &trace::Layout, classes: &[Class],
) -> Result<(), Error> {
    let mut dump = Dump { visible:None, debug:None, native_views:None, names:None, source:None,heap, layout: Some(layout), classes, limit, path: [None; MAX_ARRAY_DEPTH + 1] };
    dump.path[0] = Some(Ancestor::Object(id));
    append_output(output, b"object(", limit)?;
    append_output(output, trace::object_name(heap, id, Some(layout), classes)?, limit)?;
    append_output(output, b")#", limit)?;
    append_size(output, heap.object_display_handle(id)?, limit)?;
    append_output(output, b" (", limit)?;
    append_size(output, view.map_or(0, |a| a.len()), limit)?;
    append_output(output, b") {\n", limit)?;
    if let Some(table) = view {
        for index in 0..table.len() {
            let (key, value) = table.entry(index).ok_or(Error::InvalidProgram)?;
            append_output(output, b"  [", limit)?;
            if let Some(number) = key.as_int() {
                append_integer(output, number, limit)?;
            } else {
                let raw = key.as_bytes().ok_or(Error::InvalidProgram)?;
                let scoped = raw.strip_prefix(b"\0").and_then(|rest| {
                    let split = rest.iter().position(|&c| c == 0)?;
                    (split > 0).then_some((&rest[..split], &rest[split+1..]))
                });
                append_output(output, b"\"", limit)?;
                append_output(output, scoped.map_or(raw, |(_, k)| k), limit)?;
                append_output(output, b"\"", limit)?;
                match scoped {
                    Some((b"*", _)) => append_output(output, b":protected", limit)?,
                    Some((owner, _)) => {
                        append_output(output, b":\"", limit)?;
                        append_output(output, owner, limit)?;
                        append_output(output, b"\":private", limit)?;
                    }
                    None => {}
                }
            }
            append_output(output, b"]=>\n", limit)?;
            dump.value(output, value, 1)?;
        }
    }
    append_output(output, b"}\n", limit)
}

impl<'a> Dump<'a> {
    fn closure(&mut self, out:&mut Vec<u8>, id:ObjectId, function:usize, depth:usize)->Result<(),Error>{
        let source=self.source.ok_or(Error::UnsupportedValue)?;
        let body=source.layout.bodies.get(function).ok_or(Error::InvalidProgram)?;
        let identity=body.closure_identity.as_ref().ok_or(Error::InvalidProgram)?;
        let line=*identity.lines.last().ok_or(Error::InvalidProgram)?;
        let cap=self.heap.closure_captures(id)?.ok_or(Error::InvalidProgram)?;
        let bound=usize::from(identity.bound_this);
        let captures=cap.get(bound..).ok_or(Error::InvalidProgram)?;
        let params=&body.parameter_names;
        let limit=self.limit;
        let mut work=limit.saturating_sub(out.len());
        let name=trace::closure_name(body,source,limit,&mut work)?.ok_or(Error::InvalidProgram)?;
        let field=|out:&mut Vec<u8>,key:&[u8]|->Result<(),Error>{
            indent(out,depth+1,limit)?;
            append_output(out,b"[\"",limit)?;
            append_output(out,key,limit)?;
            append_output(out,b"\"]=>\n",limit)
        };
        append_output(out,b"object(Closure)#",limit)?;
        append_size(out,self.heap.object_display_handle(id)?,limit)?;
        append_output(out,b" (",limit)?;
        append_size(out,3+bound+usize::from(!captures.is_empty())+usize::from(!params.is_empty()),limit)?;
        append_output(out,b") {\n",limit)?;
        for (key,value) in [(b"name".as_slice(),name.as_bytes()),(b"file",source.file)]{
            field(out,key)?;
            indent(out,depth+1,limit)?;
            append_output(out,b"string(",limit)?;
            append_size(out,value.len(),limit)?;
            append_output(out,b") \"",limit)?;
            append_output(out,value,limit)?;
            append_output(out,b"\"\n",limit)?;
        }
        field(out,b"line")?;
        indent(out,depth+1,limit)?;
        append_output(out,b"int(",limit)?;
        append_integer(out,i64::from(line),limit)?;
        append_output(out,b")\n",limit)?;
        if !captures.is_empty(){
            field(out,b"static")?;
            indent(out,depth+1,limit)?;
            append_output(out,b"array(",limit)?;
            append_size(out,captures.len(),limit)?;
            append_output(out,b") {\n",limit)?;
            for (slot,value) in captures {
                let key=trace::variable(source.layout,Some(function),*slot).ok_or(Error::InvalidProgram)?;
                indent(out,depth+2,limit)?;
                append_output(out,b"[\"",limit)?;
                append_output(out,key,limit)?;
                append_output(out,b"\"]=>\n",limit)?;
                self.value(out,value,depth+2)?;
            }
            indent(out,depth+1,limit)?;
            append_output(out,b"}\n",limit)?;
        }
        if bound!=0{
            field(out,b"this")?;
            self.value(out,&cap[0].1,depth+1)?;
        }
        if !params.is_empty(){
            field(out,b"parameter")?;
            indent(out,depth+1,limit)?;
            append_output(out,b"array(",limit)?;
            append_size(out,params.len(),limit)?;
            append_output(out,b") {\n",limit)?;
            let required=params.len().saturating_sub(body.parameter_defaults.len()+usize::from(body.variadic));
            for (i,param) in params.iter().enumerate(){
                indent(out,depth+2,limit)?;
                append_output(out,b"[\"$",limit)?;
                append_output(out,param.as_bytes(),limit)?;
                append_output(out,b"\"]=>\n",limit)?;
                indent(out,depth+2,limit)?;
                append_output(out,if i<required{b"string(10) \"<required>\"\n"}else{b"string(10) \"<optional>\"\n"},limit)?;
            }
            indent(out,depth+1,limit)?;
            append_output(out,b"}\n",limit)?;
        }
        indent(out,depth,limit)?;
        append_output(out,b"}\n",limit)
    }
}
