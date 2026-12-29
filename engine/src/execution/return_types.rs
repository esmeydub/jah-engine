//! Return-value contracts for source functions and bounded weak scalar coercion.

/// The byte-exact native callable inventory is shared by type contracts and
/// function_exists(). Only implemented builtins are exposed here.
pub(super) fn builtin_callable(name: &[u8]) -> bool {
    const BUILTINS: &[&[u8]] = &[
        b"var_dump", b"print_r", b"get_class", b"get_parent_class", b"bin2hex", b"strcmp", b"strncmp", b"strcasecmp",
        b"strncasecmp", b"strlen", b"intdiv", b"range", b"str_repeat", b"count",
        b"define", b"defined", b"constant",
    ];
    super::TypeOperation::named(name).is_some()
        || super::Sequence::named(name).is_some()
        || [b"gc_enable".as_slice(), b"gc_disable", b"gc_enabled", b"ini_set", b"ini_get"].iter().any(|n|name.eq_ignore_ascii_case(n))
        || BUILTINS.iter().any(|builtin| builtin.eq_ignore_ascii_case(name))
}

use super::{
    classes, numeric_string::{self, NumericString}, scalar_cast, trace, truth,
    ArrayKey, ByteString, CastKind, CatchTypes, Class, Error, Heap, PackedValues, Value,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Builtin {
    Mixed, Void, Never, Null, False, True, Bool, Int, Float, String, Array, Object, Callable,
}

#[derive(Debug)]
pub(crate) enum Atom {
    Builtin(Builtin),
    Class(ByteString),
}

/// Any clause may match. Each atom of a clause must match without coercion.
#[derive(Debug)]
pub(crate) struct ReturnType {
    pub(crate) clauses: Vec<Vec<Atom>>,
    pub(crate) display: ByteString,
}

pub(super) struct Context<'a> {
    pub(super) heap: &'a Heap,
    pub(super) source: trace::Source<'a>,
    pub(super) classes: &'a [Class],
    pub(super) ancestors: &'a [u64],
    pub(super) body: usize,
    pub(super) pc: usize,
}

enum Decision {
    Verified { value: Value, read_again: bool },
    Mismatch(ByteString),
}

fn charge(remaining: &mut usize, cost: usize) -> Result<(), Error> {
    *remaining = remaining.checked_sub(cost).ok_or(Error::ResourceLimit)?;
    Ok(())
}

impl Context<'_> {
    fn user_class(&self, name: &[u8], work: &mut usize) -> Result<Option<usize>, Error> {
        for (index, class) in self.classes.iter().enumerate() {
            charge(work, if class.name.len() == name.len() { name.len() } else { 1 })?;
            if class.name.as_bytes().eq_ignore_ascii_case(name) {
                return Ok(Some(index));
            }
        }
        Ok(None)
    }

    fn instance_of(&self, object: crate::ObjectId, name: &[u8], work: &mut usize) -> Result<bool, Error> {
        if let Some(throwable) = self.heap.throwable(object)? {
            if name.eq_ignore_ascii_case(b"Stringable") {
                return Ok(true);
            }
            return Ok(CatchTypes::for_class(name).matches(throwable.class()));
        }
        if self.heap.closure_function(object)?.is_some() {
            return Ok(name.eq_ignore_ascii_case(b"Closure"));
        }
        let tag = self.heap.object_class(object)?;
        if tag == 0 {
            return Ok(name.eq_ignore_ascii_case(b"stdClass"));
        }
        if self.source.layout.generator(tag).is_some() {
            return Ok([b"Generator".as_slice(), b"Iterator", b"Traversable"]
                .iter().any(|class| name.eq_ignore_ascii_case(class)));
        }
        let Some(index) = self.user_class(name, work)? else { return Ok(false); };
        let actual = usize::from(tag - 1);
        Ok(self.ancestors.get(actual).is_some_and(|mask| mask & (1u64 << index) != 0))
    }

    fn static_callable(&self, class: &[u8], method: &[u8], work: &mut usize) -> Result<bool, Error> {
        let class = class.strip_prefix(b"\\").unwrap_or(class);
        let Some(index) = self.user_class(class, work)? else { return Ok(false); };
        // PHP can use the active instance for a class-qualified method
        // of the current lexical class or one of its ancestors.
        let bound = self.source.layout.bodies.get(self.body)
            .filter(|body| !body.is_static)
            .and_then(|body| body.class)
            .and_then(|class| self.ancestors.get(class))
            .is_some_and(|mask| mask & (1u64 << index) != 0);
        self.method_callable(index, method, !bound, work)
    }

    fn method_callable(&self, index: usize, method: &[u8], static_only: bool, work: &mut usize) -> Result<bool, Error> {
        let mask = self.ancestors.get(index).ok_or(Error::InvalidProgram)?;
        let scope = super::class_authority::scope(Some(self.source),Some(self.body));
        if !static_only {
            if let Some(function) = classes::lexical_private_method(Some(self.source),self.classes,index,scope,method,self.ancestors,|cost|charge(work,cost))? {
                return Ok(super::class_authority::method_access(Some(self.source),function,scope,self.ancestors)?.is_none());
            }
        }
        // Select the effective declaration before testing access. An accessible
        // ancestor cannot make an inaccessible descendant declaration callable.
        let mut effective = None;
        for (id,body) in self.source.layout.bodies.iter().enumerate() {
            charge(work, if body.name.len() == method.len() { method.len() } else { 1 })?;
            let Some(owner) = body.class else { continue; };
            if owner >= self.classes.len() { return Err(Error::InvalidProgram); }
            if mask & (1u64 << owner) != 0 && body.name.as_bytes().eq_ignore_ascii_case(method)
                && effective.is_none_or(|(_,previous)|owner>previous) {
                effective=Some((id,owner));
            }
        }
        let Some((function,_)) = effective else { return Ok(false); };
        let body = &self.source.layout.bodies[function];
        Ok((!static_only || body.is_static)
            && super::class_authority::method_access(Some(self.source),function,scope,self.ancestors)?.is_none())
    }

    pub(super) fn callable(&self, value: &Value, work: &mut usize) -> Result<bool, Error> {
        match value {
            Value::Bytes(name) => {
                let name = name.as_bytes();
                charge(work, name.len().saturating_add(1))?;
                if let Some(index) = name.windows(2).position(|pair| pair == b"::") {
                    return self.static_callable(&name[..index], &name[index + 2..], work);
                }
                let name = name.strip_prefix(b"\\").unwrap_or(name);
                if builtin_callable(name) {
                    return Ok(true);
                }
                for body in &self.source.layout.bodies {
                    charge(work, if body.name.len() == name.len() { name.len() } else { 1 })?;
                    if body.class.is_none() && body.name.as_bytes() != b"{closure}" && body.name.as_bytes().eq_ignore_ascii_case(name) {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            Value::Array(array) if array.len() == 2 => {
                let Some(receiver) = array.get(&ArrayKey::int(0)) else { return Ok(false); };
                let Some(method) = array.get(&ArrayKey::int(1)) else { return Ok(false); };
                let Value::Bytes(method) = self.heap.dereference(method)? else { return Ok(false); };
                let method = method.as_bytes();
                match self.heap.dereference(receiver)? {
                    Value::Bytes(class) => self.static_callable(class.as_bytes(), method, work),
                    Value::Object(object) => {
                        if self.heap.throwable(*object)?.is_some() {
                            return Ok(classes::ThrowableMethod::named(method).is_some());
                        }
                        let tag = self.heap.object_class(*object)?;
                        if tag == 0 { return Ok(false); }
                        self.method_callable(usize::from(tag - 1), method, false, work)
                    }
                    _ => Ok(false),
                }
            }
            Value::Object(id) => {
                charge(work, 1)?;
                if self.heap.closure_function(*id)?.is_some() { return Ok(true); }
                let class = self.heap.object_class(*id)?;
                if class == 0 { return Ok(false); }
                self.method_callable(usize::from(class - 1), b"__invoke", false, work)
            }
            _ => Ok(false),
        }
    }

    fn exact(&self, atom: &Atom, value: &Value, work: &mut usize) -> Result<bool, Error> {
        charge(work, 1)?;
        Ok(match (atom, value) {
            (Atom::Builtin(Builtin::Mixed), _) => true,
            (Atom::Builtin(Builtin::Null), Value::Null)
            | (Atom::Builtin(Builtin::False), Value::Bool(false))
            | (Atom::Builtin(Builtin::True), Value::Bool(true))
            | (Atom::Builtin(Builtin::Bool), Value::Bool(_))
            | (Atom::Builtin(Builtin::Int), Value::Int(_))
            | (Atom::Builtin(Builtin::Float), Value::Float(_))
            | (Atom::Builtin(Builtin::String), Value::Bytes(_))
            | (Atom::Builtin(Builtin::Array), Value::Array(_))
            | (Atom::Builtin(Builtin::Object), Value::Object(_)) => true,
            (Atom::Class(name), Value::Object(id)) => self.instance_of(*id, name.as_bytes(), work)?,
            (Atom::Builtin(Builtin::Callable), value) => self.callable(value, work)?,
            _ => false,
        })
    }
}

impl ReturnType {
    fn allows(&self, builtin: Builtin) -> bool {
        self.clauses.iter().any(|clause| {
            matches!(clause.as_slice(), [Atom::Builtin(atom)] if *atom == builtin)
        })
    }

    pub(super) fn matches_exactly(&self, value: &Value, context: &Context<'_>, work: &mut usize) -> Result<bool, Error> {
        for clause in &self.clauses {
            let mut matched = true;
            for atom in clause {
                if !context.exact(atom, value, work)? {
                    matched = false;
                    break;
                }
            }
            // A missing clause is malformed metadata, never an unconstrained
            // match. General parameter validation rejects it before execution.
            if matched && !clause.is_empty() { return Ok(true); }
        }
        Ok(false)
    }

    pub(super) fn coerce(
        &self, value: &Value, context: &Context<'_>, string_limit: usize, work: &mut usize,
        trace_work: &mut usize, output: &mut Vec<u8>, output_limit: usize,
    ) -> Result<Option<Value>, Error> {
        let choices = ScalarCoercion { int: self.allows(Builtin::Int), float: self.allows(Builtin::Float),
            string: self.allows(Builtin::String), boolean: self.allows(Builtin::Bool) };
        coerce(value, choices, context, string_limit, work, trace_work, output, output_limit)
    }
}

fn to_integer(number: f64) -> Option<i64> {
    (-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0)
        .contains(&number).then(|| number as i64)
}

fn notify_loss(
    original: &Value, number: f64, context: &Context<'_>,
    output: &mut Vec<u8>, output_limit: usize,
) -> Result<(), Error> {
    if number.trunc() == number { return Ok(()); }
    super::diagnostics::Context {
        source: context.source, body: (context.body!=usize::MAX).then_some(context.body), pc: context.pc,
    }.integer_precision_loss(original, number, output, output_limit)
}

pub(super) struct ScalarCoercion {
    pub(super) int: bool,
    pub(super) float: bool,
    pub(super) string: bool,
    pub(super) boolean: bool,
}

pub(super) fn coerce(
    value: &Value, choices: ScalarCoercion, context: &Context<'_>, string_limit: usize, work: &mut usize,
    trace_work: &mut usize, output: &mut Vec<u8>, output_limit: usize,
) -> Result<Option<Value>, Error> {
    let ScalarCoercion { int, float, string, boolean } = choices;
    // The exact alternatives were tried first. PHP permits only integer
    // widening for strict scalar arguments, returns and property writes.
    if context.source.layout.strict_types {
        return Ok(match value {
            Value::Int(i) if float => Some(Value::Float(*i as f64)),
            _=>None,
        });
    }
    if let Value::Object(id) = value {
        if string && context.heap.throwable(*id)?.is_some() {
            let text = trace::render(context.heap, *id, context.source.file, false, string_limit, trace_work)?;
            return Ok(Some(Value::Bytes(ByteString::from_bytes(&text, string_limit)?)));
        }
        return Ok(None);
    }
    let number = match value {
        Value::Int(value) => Some(NumericString::Int(*value)),
        Value::Bool(value) => Some(NumericString::Int(i64::from(*value))),
        Value::Float(value) => Some(NumericString::Float { value: *value, overflow: 0 }),
        Value::Bytes(bytes) if int || float => {
            if bytes.len() > string_limit {
                return Err(Error::ResourceLimit);
            }
            charge(work, bytes.len().saturating_add(1))?;
            numeric_string::classify(bytes.as_bytes())
        }
        Value::Bytes(_) => None,
        _ => return Ok(None),
    };
    if let Some(number) = number {
        match number {
            NumericString::Int(value) if int => return Ok(Some(Value::Int(value))),
            NumericString::Float { value, .. } if float && int => return Ok(Some(Value::Float(value))),
            NumericString::Float { value: number, .. } if int => {
                if let Some(integer) = to_integer(number) {
                    notify_loss(value, number, context, output, output_limit)?;
                    return Ok(Some(Value::Int(integer)));
                }
            }
            _ => {}
        }
        if float {
            return Ok(Some(Value::Float(number.float())));
        }
    }
    if string {
        return Ok(Some(scalar_cast::apply(CastKind::String, value, string_limit, work)?));
    }
    if boolean {
        return Ok(Some(Value::Bool(truth(value)?)));
    }
    Ok(None)
}

fn verify(
    value: Option<&Value>, context: &Context<'_>, string_limit: usize, work: &mut usize,
    trace_work: &mut usize, output: &mut Vec<u8>, output_limit: usize,
) -> Result<Decision, Error> {
    let body = context.source.layout.bodies.get(context.body).ok_or(Error::InvalidProgram)?;
    let spec = body.return_type.as_ref().ok_or(Error::InvalidProgram)?;
    if let Some(value) = value {
        if spec.matches_exactly(value, context, work)? {
            return Ok(Decision::Verified {
                value: value.share(),
                read_again: matches!(value, Value::Null) && !spec.allows(Builtin::Mixed),
            });
        }
        if let Some(value) = spec.coerce(value, context, string_limit, work, trace_work, output, output_limit)? {
            return Ok(Decision::Verified { value, read_again: false });
        }
    } else if spec.allows(Builtin::Void) {
        return Ok(Decision::Verified { value: Value::Null, read_again: false });
    }
    let owner = body.class.map(|class| {
        context.source.layout.classes.get(class).map(ByteString::as_bytes).ok_or(Error::InvalidProgram)
    }).transpose()?;
    let closure = trace::closure_name(body, context.source, string_limit, trace_work)?;
    let name_for_error = closure.as_ref().map_or(context.source.layout.display_name(body), ByteString::as_bytes);
    let message = trace::return_type_message(
        owner, name_for_error, spec.display.as_bytes(), spec.allows(Builtin::Never), value,
        context.heap, context.source.layout, context.classes, string_limit, trace_work,
    )?;
    Ok(Decision::Mismatch(message))
}

/// Read and verify within the source frame, before a return or exception can
/// enter its finalizer. The destination is a separate compiler temporary.
#[cold]
#[inline(never)]
pub(super) fn execute(
    src: Option<usize>, dst: usize, slots: &mut PackedValues, context: Context<'_>,
    string_limit: usize, work: &mut usize, trace_work: &mut usize, output: &mut Vec<u8>,
    output_limit: usize,
) -> Result<Option<ByteString>, Error> {
    if matches!(slots.get(dst), Some(Value::Reference(_))) {
        return Err(Error::InvalidProgram);
    }
    let warning_source = Some(&context.source).filter(|source| source.settings.is_some());
    let read = |index, output: &mut Vec<u8>| super::read_with_diagnostics(
        context.heap, slots, index, warning_source, Some(context.body), context.pc, output, output_limit,
    );
    let value = src.map(|index| read(index, output)).transpose()?;
    match verify(value, &context, string_limit, work, trace_work, output, output_limit)? {
        Decision::Mismatch(message) => Ok(Some(message)),
        Decision::Verified { value, read_again } => {
            if read_again {
                let index = src.ok_or(Error::InvalidProgram)?;
                if matches!(super::read_raw(context.heap, slots, index)?, Value::Undefined) {
                    // PHP verifies nullable undefined as null first, then
                    // fetches the undefined variable for the actual return.
                    read(index, output)?;
                }
            }
            super::replace(slots, dst, value)?;
            Ok(None)
        }
    }
}
