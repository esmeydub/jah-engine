//! Register VM for scalars, composite arrays, iteration and user functions. Initial variable aliases and stdClass identity; full lifecycle and coercions remain pending.
use crate::{ArrayKey, ByteString, DataError, PackedValues, PhpArray, Value, Heap, HeapError};

use crate::lifecycle::direct_links::{binding, BindingKind};
use crate::data::FrameStorage;

mod numeric;
mod sequence;
mod ini_quantity;
mod trace_table;
pub use sequence::Sequence;
pub(crate) mod request;
pub(crate) mod handlers;
pub use handlers::DiagnosticEvent;
pub(crate) mod exceptions;
mod unwind;
pub(crate) mod trace;
pub(crate) mod return_types;
pub use exceptions::{CatchClause, CatchTypes, ThrowableClass};
use exceptions::{ArithmeticFault, ImplicitThrowable};
use unwind::{Action, Continuation, Exit, Raised, Unwind};
mod strict_array;
mod string_bits;
mod power;
mod numeric_string;
mod string_compare;
mod arithmetic_coercion;
mod parameters;
pub use parameters::{GeneralParameterType, ParameterKind, ParameterType};
mod integer_coercion;
mod string_increment;
mod array_union;
mod array_compare;
mod scalar_cast;
mod aggregate_cast;
use aggregate_cast::{cast_object,cast_array};
mod float_text;
mod var_dump;
pub mod units;
mod comparison_work;
mod string_operation_work;
mod diagnostics;
pub(crate) mod global_constants;
mod string_offset;
mod dimension_assign;
pub(crate) mod element_alias;
pub(crate) mod classes;
pub(crate) mod class_authority;
pub(crate) mod static_method_name;
pub use classes::{Class, Method, MAX_CLASSES, MAX_CLASS_PROPERTIES, MAX_CLASS_METHODS, MAX_CLASS_NAME, CLASS_METADATA_LIMIT, CLASS_WORK};

mod integer_range;
mod callables;
mod callback_arguments;
mod type_inspection;
pub use type_inspection::TypeOperation;

pub const ARRAY_ENTRIES: usize = 262_144;
pub const MAX_FUNCTIONS: usize = 128;
pub const MAX_ARGS: usize = 32;
pub(crate) const MAX_INTERPOLATION_PARTS: usize = 32;
pub const MAX_CALL_DEPTH: usize = 64;
pub const MAX_ACTIVE_SLOTS: usize = 65_536;
pub const MAX_IDENTITY_NODES: usize = 65_536;
pub const MAX_OBJECT_FIELDS: usize = 256;
// Allocation-pressure safepoints. These are logical experimental limits, not bytes.
const GC_INTERVAL: usize = 4096;
const GC_TRACE_LIMIT: usize = 1_048_576;
const GC_TOTAL_WORK: usize = 64 * 1024 * 1024;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrayMode { Contiguous, Segmented }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op { Add, Sub, Mul, Pow, Div, Mod, StrictEq, StrictNe, LooseEq, LooseNe, Spaceship, Less, LessEq, Greater, GreaterEq, Concat, BitAnd, BitOr, BitXor, ShiftLeft, ShiftRight, IncrementNumeric, DecrementNumeric }
impl Op {
    pub(crate) fn arithmetic_symbol(self) -> Option<&'static [u8]> {
        Some(match self {
            Self::Add => b"+",
            Self::Sub => b"-",
            Self::Mul => b"*",
            Self::Pow => b"**",
            Self::Div => b"/",
            Self::Mod => b"%",
            Self::BitAnd => b"&",
            Self::BitOr => b"|",
            Self::BitXor => b"^",
            Self::ShiftLeft => b"<<",
            Self::ShiftRight => b">>",
            _ => return None,
        })
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp { Plus, Minus, BitNot }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastKind { Int, Float, String, Array, Object }
#[derive(Debug, Clone, Copy)]
pub enum InstanceType {
    User(usize),
    Generator,
    StdClass,
    Throwable(CatchTypes),
    Absent,
}

#[derive(Debug,Clone,Copy)]
pub enum LiveEdit{Set(Option<usize>,usize), Remove(usize), Snapshot(usize)}
/// How to probe a property in a context that suppresses undefined reads.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum QuietPropertyMode { Isset, Empty, Value }

#[derive(Debug)]
pub enum Instruction {
    LiveEdit{array:usize,cursor:usize,edit:LiveEdit},
    SpreadCheck{array:usize,key:usize},
    GcControl{dst:usize,enable:Option<bool>,ini:bool},
    Sequence{dst:usize,op:Sequence,args:Vec<usize>},
    ObjectVars { dst: usize, src: usize },
    PropertyUpdateGuard { object:usize, name:ByteString, value:usize, increment:bool },
    BindGlobal { dst: usize, root: usize },
    BindAlias { dst: usize, src: usize },
    ElementAlias { dst: usize, array: usize, key: usize },
    ElementBind { array: usize, key: usize, src: usize },
    // Fixed two-dimensional scalar terminal. The ancestor is an ordinary table.
    ElementPathAlias { dst: usize, array: usize, parent: usize, key: usize },
    ElementPathBind { array: usize, parent: usize, key: usize, src: usize },
    ElementPathGet { dst: usize, array: usize, parent: usize, key: usize, quiet: bool },
    PropertyAlias { dst: usize, object: usize, name: ByteString },
    PropertyBind { object: usize, name: ByteString, src: usize },
    PropertyUnset { object: usize, name: ByteString },
    ObjectNew { dst: usize },
    ErrorExceptionNew { dst:usize,args:[Option<usize>;6] },
    ThrowableNew { dst: usize, class: ThrowableClass, args: [Option<usize>; 3] },
    Throw { src: usize },
    BindClosure{dst:usize,closure:usize,object:usize,scope:Option<usize>,invoke:bool},
    MissingMethod {receiver:usize,name:ByteString},
    StaticConstructorFault { message: Option<ByteString> },
    ResolveStaticMethodName { target: usize, name: usize, names: static_method_name::StaticMethodNames },
    StaticCallArityFault,
    ClassNew { dst: usize, class: usize },
    InstanceOf { dst: usize, src: usize, target: InstanceType },
    GetClass { dst: usize, src: usize },
    TypeInspect { dst: usize, src: usize, op: TypeOperation },
    // Capture and verify the receiver before evaluating source arguments.
    MethodReceiver { dst: usize, src: usize, class: usize },
    // Receiver is argument zero; class and function are verified against the module descriptor.
    MethodCall { dst: usize, class: usize, function: usize, args: Vec<usize> },
    MethodNamedReceiver { dst: usize, src: usize, name: ByteString },
    MethodNamedCall { dst: usize, name: ByteString, args: Vec<usize> },
    /// Invoke a source-linked user function by a snapshotted string callback.
    /// Builtin, method, closure and autoload callable domains remain explicit.
    DynamicCall { dst: usize, callable: usize, args: Vec<usize> },
    ExceptionHandler {dst:usize,src:Option<usize>},
    ShutdownRegister {args:Vec<usize>},
    RequestCall {dst:usize,callable:usize,args:Vec<usize>},
    TrackDestructor {src:usize},
    Drain {dst:usize,args:Vec<usize>,shutdown:bool},
    RequestEnd {base:usize},
    HandlerSet {dst:usize,root:usize,src:usize,level:usize},
    HandlerRestore {dst:usize},
    DiagnosticPrepare {base:usize,src:usize,level:Option<usize>,event:DiagnosticEvent},
    HandlerCall {dst:usize,callable:usize,args:Vec<usize>},
    DiagnosticFinish {base:usize},
    /// Capture entries are (source register, callee register, by_reference).
    /// By-value values are snapshots; by-reference entries share a validated
    /// heap cell. No separate Rust reference graph or borrowed frame handles.
    CreateClosure { dst: usize, function: usize, captures: Vec<(usize, usize, bool)> },
    /// Source-order materialized argument table for call_user_func_array().
    /// Resolves only already linked user functions and methods; never evals code.
    DynamicArrayCall { dst: usize, callable: usize, arguments: usize },
    /// Source-linked access check before arguments of a static method are evaluated.
    StaticMethodAccess { function: usize },
    ComputedRead {dst:usize, object:usize, key:usize, quiet:Option<QuietPropertyMode>},
    PropertyGet { dst: usize, object: usize, name: ByteString },
    QuietPropertyGet { dst: usize, object: usize, name: ByteString, mode: QuietPropertyMode },
    PropertySet { object: usize, name: ByteString, src: usize },
    Call { dst: usize, function: usize, args: Vec<usize> },
    Const { dst: usize, value: Value },
    /// Source-linked global constant operations, resolved in execution order.
    DeclareGlobalConstant { name: ByteString, src: usize },
    ReadGlobalConstant { dst: usize, name: ByteString, fallback: Option<ByteString> },
    DefineGlobalConstant { dst: usize, name: usize, value: usize, case_insensitive: Option<usize> },
    LookupGlobalConstant { dst: usize, name: usize, defined: bool },
    Copy { dst: usize, src: usize },
    // Proven local compiler temporary; explicit consumption, never dereference.
    MoveTemporary { dst: usize, src: usize },
    Binary { dst: usize, op: Op, left: usize, right: usize },
    Unary { dst: usize, op: UnaryOp, src: usize },
    Cast { dst: usize, kind: CastKind, src: usize },
    Truth { dst: usize, src: usize, negate: bool },
    Jump { target: usize },
    JumpIfFalse { src: usize, target: usize },
    Terminate { src: usize },
    Return { src: usize },
    // Source-only type check before ordinary return enters the unwind path.
    VerifyReturn { src: Option<usize>, dst: usize },
    VerifyParameter { slot: usize, name: ByteString, contract: ParameterType, variadic: bool, by_ref: bool },
    // Source-only general type check. General by-reference contracts are closed.
    VerifyGeneralParameter { slot: usize, name: ByteString, contract: GeneralParameterType, variadic: bool },
    Leave { target: usize, cleanup: Vec<usize> },
    FinallyRegion { entry: usize, finish: usize, protected_cleanup: Vec<usize>, handler_cleanup: Vec<usize> },
    FinallyEnd { region: usize },
    TryRegion { protected_end: usize, after: usize, catches: Vec<CatchClause>, cleanup: Vec<usize> },
    UnhandledMatch,
    MatchFailure { subject: usize },
    Emit { src: usize },
    CloneObject { dst:usize, src:usize, temporary:bool },
    CloneCall { dst:usize, args:Vec<usize> },
    DebugCall { dst: usize, args: Vec<usize> },
    VarDump { args: Vec<usize> },
    /// Bounded read-only rendering, returning either true or the rendered bytes.
    PrintR { dst: usize, src: usize, return_flag: Option<usize> },
    IntDiv { dst: usize, left: usize, right: usize },
    Relation {dst:usize,src:usize,rhs:usize,strict:bool,allow_string:bool,dynamic:bool},
    LexicalClass{dst:usize,owner:usize},
    ParentClass{dst:usize,src:Option<usize>,handled:bool},
    CalledClass {dst:usize},
    PrintTrace{table:bool,dst:usize,options:Option<usize>,limit:Option<usize>},
    FrameArgs {dst:usize,index:Option<usize>,count:bool},
    AliasConflict {name:ByteString,interface:bool,line:u32},
    Deprecation {message:ByteString},
    Silence {begin:bool},
    ErrorReporting {dst:usize,src:usize},
    StringLength { dst: usize, src: usize },
    StringRepeat { dst: usize, src: usize, times: usize },
    Bin2Hex { dst: usize, src: usize },
    StringCompare { dst: usize, left: usize, right: usize, length: Option<usize>, ignore_case: bool },
    Interpolate { dst: usize, parts: Vec<usize> },
    ArrayNew { dst: usize },
    IntegerRange { dst: usize, start: usize, end: usize, step: Option<usize> },
    ArrayGet { dst: usize, array: usize, key: usize },
    QuietArrayGet { dst: usize, array: usize, key: usize },
    // PHP list assignment does not treat strings as offset-addressable arrays.
    DestructureGet { dst: usize, array: usize, key: usize },
    Presence { dst: usize, src: usize, empty: bool },
    NullsafeCheck { dst: usize, src: usize },
    // Simple keyed assignment only; compound/quiet/append retain their distinct contracts.
    DimensionAssign { root: usize, property: Option<ByteString>, parents: Vec<usize>, key: usize, src: usize, result: Option<usize> },
    ArraySet { array: usize, key: Option<usize>, src: usize },
    ArrayPathSet { array: usize, parents: Vec<usize>, key: Option<usize>, src: usize },
    ArrayPathUnset { array: usize, keys: Vec<usize> },
    PropertyArraySet { object: usize, name: ByteString, parents: Vec<usize>, key: Option<usize>, src: usize },
    PropertyArrayUnset { object: usize, name: ByteString, keys: Vec<usize> },
    ArrayCount { dst: usize, array: usize },
    Clear { slot: usize },
    ArrayUnset { array: usize, key: usize },
    // Compiler-owned snapshot and cursor slots; value and key may alias each other.
    ForeachNext { snapshot: usize, cursor: usize, key: Option<usize>, value: usize, end: usize },
    // Closed reference traversal: ordinary named flat table, scalar cursor,
    // no table snapshot or borrowed bucket crossing an instruction boundary.
    ForeachRefStart { array: usize, cursor: usize },
    ForeachRefNext { array: usize, cursor: usize, key: Option<usize>, value: usize, end: usize },
    ForeachRefEnd { cursor: usize },
    // Closed by-value iteration: one real table owner, scalar fetches and
    // ordinary destination writes. Both hidden slots are region-exclusive.
    ForeachValueStart { array: usize, snapshot: usize, cursor: usize },
    ForeachValueNext { snapshot: usize, cursor: usize, key: Option<usize>, value: usize, end: usize },
    ForeachValueEnd { snapshot: usize, cursor: usize },
}
#[derive(Debug)]
pub struct Function { pub code: Vec<Instruction>, pub slots: usize, pub params: usize, pub ref_mask: u32 }
#[derive(Debug, Clone, Copy)]
pub struct Limits { pub slots: usize, pub instructions: usize, pub steps: usize, pub string_bytes: usize }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    ExitStatus(i32),
    ResourceLimit, InvalidProgram, InvalidSlot, InvalidTarget, UnsupportedValue,
    UndefinedSlot, UnsupportedOperands, DivisionByZero, ModuloByZero, IntegerDivisionOverflow, NegativeShift, DeprecatedZeroPower,
    UncaughtThrown(ThrowableClass), ThrowNonObject, ThrowNonThrowable, StringAppend,
    StepLimit, UnhandledMatch, CallDepth, InvalidFunction, ArgumentCount, ReferenceArgument, MissingReturn, InvalidArrayKey, MissingArrayKey, MissingStringOffset, MissingProperty, Heap(HeapError), Data(DataError),
}
/// PHP arithmetic exception information available without allocating a PHP object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArithmeticException {
    pub class: &'static str,
    pub message: &'static str,
}

impl Error {
    pub fn arithmetic_exception(self) -> Option<ArithmeticException> {
        let fault = ArithmeticFault::from_error(self)?;
        Some(ArithmeticException { class: fault.class().name(), message: fault.message() })
    }
}

impl From<HeapError> for Error { fn from(e: HeapError) -> Self { Self::Heap(e) } }
impl From<DataError> for Error { fn from(e: DataError) -> Self { Self::Data(e) } }
#[derive(Clone, Copy)]
enum Number { Int(i64), Float(f64) }
impl Number {
    fn from(v: &Value) -> Result<Self, Error> { match v {
        Value::Int(x) => Ok(Self::Int(*x)), Value::Float(x) => Ok(Self::Float(*x)),
        _ => Err(Error::UnsupportedOperands),
    }}
    fn float(self) -> f64 { match self { Self::Int(x) => x as f64, Self::Float(x) => x } }
}
fn scalar(v: &Value) -> bool { matches!(v, Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::Bytes(_)) }

// Raw IR retains its scalar and closure restriction. Source methods can
// transfer ordinary PHP values while both frames are rooted. References
// are dereferenced by Return; arrays retain the shared COW backing.
fn scalar_or_closure(heap: &Heap, value: &Value) -> Result<bool, Error> {
    if scalar(value) { return Ok(true); }
    if let Value::Object(id) = value { return Ok(heap.closure_function(*id)?.is_some()); }
    Ok(false)
}
fn identity_value(v: &Value) -> bool { scalar(v) || matches!(v, Value::Object(_)) }
fn compound_value(v: &Value) -> bool { identity_value(v) || matches!(v, Value::Array(_)) }
pub(crate) fn truth(v: &Value) -> Result<bool, Error> { Ok(match v {
    Value::Null => false, Value::Bool(x) => *x, Value::Int(x) => *x != 0,
    Value::Float(x) => *x != 0.0, Value::Bytes(x) => !x.is_empty() && x.as_bytes() != b"0",
    Value::Array(a) => !a.is_empty(),
    Value::Object(_) => true,
    _ => return Err(Error::UnsupportedValue),
}) }
// A single semantic implementation serves the general and numeric routes.
pub(crate) fn unary(op: UnaryOp, v: &Value, string_limit: usize) -> Result<Value, Error> {
    match (op,v) {
        (UnaryOp::Plus | UnaryOp::Minus, _) => {
            let n = match Number::from(v) {
                Ok(n) => n,
                Err(_) => arithmetic_coercion::number(v, string_limit)?,
            };
            Ok(match (op,n) {
                (UnaryOp::Plus,Number::Int(x)) => Value::Int(x),
                (UnaryOp::Plus,Number::Float(x)) => Value::Float(x),
                (UnaryOp::Minus,Number::Int(x)) => x.checked_neg().map(Value::Int).unwrap_or_else(||Value::Float(-(x as f64))),
                (UnaryOp::Minus,Number::Float(x)) => Value::Float(-x),
                _ => return Err(Error::UnsupportedOperands),
            })
        },
        (UnaryOp::BitNot,Value::Int(x)) => Ok(Value::Int(!*x)),
        (UnaryOp::BitNot,Value::Float(x)) => Ok(Value::Int(!integer_coercion::exact_float(*x)?)),
        (UnaryOp::BitNot,Value::Bytes(x)) => string_bits::complement(x, string_limit),
        _ => Err(Error::UnsupportedOperands),
    }
}
/// Scalar operations, array comparisons and ordered array union.
pub fn binary(op: Op, a: &Value, b: &Value, string_limit: usize) -> Result<Value, Error> {
    if array_union::applies(op,a,b) {
        let mut remaining = array_union::TOTAL_WORK;
        return array_union::union(a,b,false,&mut remaining);
    }
    if array_compare::applies(op,a,b) {
        let mut remaining = strict_array::TOTAL_WORK;
        return array_compare::compare(op,a,b,&mut remaining,string_limit);
    }
    if strict_array::applies(op,a,b) {
        let mut remaining = strict_array::TOTAL_WORK;
        return strict_array::compare(op,a,b,&mut remaining);
    }
    if matches!(op, Op::StrictEq | Op::StrictNe) && (matches!(a, Value::Object(_)) || matches!(b, Value::Object(_))) && identity_value(a) && identity_value(b) {
        let equal = matches!((a,b), (Value::Object(x), Value::Object(y)) if x == y);
        return Ok(Value::Bool(if op == Op::StrictEq {equal} else {!equal}));
    }
    if !scalar(a) || !scalar(b) { return Err(Error::UnsupportedValue); }
    if matches!(op, Op::StrictEq | Op::StrictNe) { let equal = match (a,b) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Float(x), Value::Float(y)) => x == y,
        (Value::Bytes(x), Value::Bytes(y)) => x.shares_storage(y) || x.as_bytes() == y.as_bytes(),
        _ => false,
    }; return Ok(Value::Bool(if op == Op::StrictEq {equal} else {!equal})); }
    if op == Op::Concat {
        let mut remaining = scalar_cast::TOTAL_WORK;
        return scalar_cast::concat(a,b,string_limit,&mut remaining);
    }
    if let (Value::Bytes(x), Value::Bytes(y)) = (a,b) {
        if matches!(op, Op::BitAnd | Op::BitOr | Op::BitXor) {
            return string_bits::binary(op, x, y, string_limit);
        }
    }
    // String comparison is a separate semantic domain; strict identity and
    // bytewise bit operations above retain their original behavior.
    if matches!(a, Value::Bytes(_)) || matches!(b, Value::Bytes(_)) {
        if matches!(op, Op::LooseEq | Op::LooseNe | Op::Spaceship | Op::Less | Op::LessEq | Op::Greater | Op::GreaterEq) {
            return string_compare::compare(op,a,b,string_limit);
        }
    }
    // Comparison-only truth conversion for non-string scalar null/bool.
    if matches!(op, Op::LooseEq | Op::LooseNe | Op::Spaceship | Op::Less | Op::LessEq | Op::Greater | Op::GreaterEq)
        && (matches!(a, Value::Null | Value::Bool(_)) || matches!(b, Value::Null | Value::Bool(_))) {
        let (i,j) = (truth(a)?,truth(b)?);
        return Ok(match op {
            Op::LooseEq => Value::Bool(i == j), Op::LooseNe => Value::Bool(i != j),
            Op::Spaceship => Value::Int(if i == j {0} else if !i { -1 } else {1}),
            Op::Less => Value::Bool(!i && j), Op::LessEq => Value::Bool(!i || j),
            Op::Greater => Value::Bool(i && !j), Op::GreaterEq => Value::Bool(i || !j),
            _ => return Err(Error::UnsupportedOperands),
        });
    }
    // Compiler-owned scalar updates always carry an integer one. Keep
    // their string/null rules distinct from ordinary arithmetic conversion.
    if matches!(op, Op::IncrementNumeric | Op::DecrementNumeric) && matches!(b, Value::Int(1)) {
        match a {
            Value::Bytes(s) => return string_increment::update(s,op == Op::IncrementNumeric,string_limit),
            Value::Null if op == Op::IncrementNumeric => return Ok(Value::Int(1)),
            _ => {},
        }
    }
    let (x,y) = match (Number::from(a), Number::from(b)) {
        (Ok(Number::Int(i)), Ok(Number::Int(j))) => (Number::Int(i),Number::Int(j)),
        _ if integer_coercion::binary_operator(op) => (
            Number::Int(integer_coercion::integer(a,string_limit)?),
            Number::Int(integer_coercion::integer(b,string_limit)?),
        ),
        (Ok(x), Ok(y)) => (x,y),
        _ if matches!(op, Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Pow) => (
            arithmetic_coercion::number(a,string_limit)?,
            arithmetic_coercion::number(b,string_limit)?,
        ),
        _ => return Err(Error::UnsupportedOperands),
    };
    if op == Op::Pow { return power::evaluate(x,y); }
    if let (Number::Int(i), Number::Int(j)) = (x,y) {
        return Ok(match op {
            Op::Add | Op::IncrementNumeric => i.checked_add(j).map(Value::Int).unwrap_or_else(|| Value::Float(i as f64 + j as f64)),
            Op::Sub | Op::DecrementNumeric => i.checked_sub(j).map(Value::Int).unwrap_or_else(|| Value::Float(i as f64 - j as f64)),
            Op::Mul => i.checked_mul(j).map(Value::Int).unwrap_or_else(|| Value::Float(i as f64 * j as f64)),
            Op::Div => {
                if j == 0 { return Err(Error::DivisionByZero); }
                if let Some(q) = i.checked_div(j) {
                    if i % j == 0 { Value::Int(q) } else { Value::Float(i as f64 / j as f64) }
                } else { Value::Float(i as f64 / j as f64) }
            },
            Op::Mod => { if j == 0 { return Err(Error::ModuloByZero); } Value::Int(i.checked_rem(j).unwrap_or(0)) },
            Op::BitAnd => Value::Int(i & j), Op::BitOr => Value::Int(i | j), Op::BitXor => Value::Int(i ^ j),
            Op::ShiftLeft | Op::ShiftRight => {
                if j < 0 { return Err(Error::NegativeShift); }
                if j >= i64::BITS as i64 {
                    Value::Int(if op == Op::ShiftRight && i < 0 { -1 } else { 0 })
                } else {
                    let count = u32::try_from(j).map_err(|_| Error::NegativeShift)?;
                    // PHP discards high bits; only the count is bounded, not the result.
                    Value::Int(if op == Op::ShiftLeft { i.wrapping_shl(count) } else { i.wrapping_shr(count) })
                }
            },
            Op::LooseEq => Value::Bool(i == j), Op::LooseNe => Value::Bool(i != j),
            Op::Spaceship => Value::Int(if i == j {0} else if i < j {-1} else {1}),
            Op::Less => Value::Bool(i < j), Op::LessEq => Value::Bool(i <= j),
            Op::Greater => Value::Bool(i > j), Op::GreaterEq => Value::Bool(i >= j),
            _ => return Err(Error::UnsupportedOperands),
        });
    }
    let (x,y) = (x.float(),y.float());
    Ok(match op {
        Op::Add | Op::IncrementNumeric => Value::Float(x+y), Op::Sub | Op::DecrementNumeric => Value::Float(x-y), Op::Mul => Value::Float(x*y),
        Op::Div => { if y == 0.0 { return Err(Error::DivisionByZero); } Value::Float(x/y) },
        Op::LooseEq => Value::Bool(x == y), Op::LooseNe => Value::Bool(x != y),
        // PHP spaceship returns +1 for unordered NaN comparisons in either direction.
        Op::Spaceship => Value::Int(if x == y {0} else if x < y {-1} else {1}),
        Op::Less => Value::Bool(x < y), Op::LessEq => Value::Bool(x <= y),
        Op::Greater => Value::Bool(x > y), Op::GreaterEq => Value::Bool(x >= y), _ => return Err(Error::UnsupportedOperands),
    })
}
/// Validate the entire instruction slice (including unreachable instructions), before allocating slots.
fn validate(program: &[Instruction], slots: usize, limits: Limits, functions: &[Function], classes: &[Class], frame: Option<&Function>, linked:bool) -> Result<(bool, bool, bool), Error> {
    if program.is_empty() { return Err(Error::InvalidProgram); }
    if slots > limits.slots || program.len() > limits.instructions { return Err(Error::ResourceLimit); }
    let slot = |s| if s < slots { Ok(()) } else { Err(Error::InvalidSlot) };
    let parameter_entries = program.iter().take_while(|instruction| matches!(instruction,
        Instruction::VerifyParameter { .. } | Instruction::VerifyGeneralParameter { .. })).count();
    let target = |t| if t >= parameter_entries && t < program.len() { Ok(()) } else { Err(Error::InvalidTarget) };
    let mut element_domain=false;
    let mut has_handlers = false;
    let mut has_finally = false;
    let mut last_parameter = None;
    let mut silence_depth=0usize;
    for (pc, i) in program.iter().enumerate() { match i {
        Instruction::ElementPathAlias { dst,array,parent,key } | Instruction::ElementPathGet { dst,array,parent,key,.. } => {
            slot(*dst)?;slot(*array)?;slot(*parent)?;slot(*key)?;
            if dst==array || array==parent || array==key || dst==parent || dst==key{return Err(Error::InvalidProgram);}
            element_domain=true;
        },
        Instruction::ElementPathBind { array,parent,key,src } => {
            slot(*array)?;slot(*parent)?;slot(*key)?;slot(*src)?;
            if array==src || array==parent || array==key{return Err(Error::InvalidProgram);}
            element_domain=true;
        },
        Instruction::ElementBind { array,key,src } => {slot(*array)?;slot(*key)?;slot(*src)?;if array==src{return Err(Error::InvalidProgram);}element_domain=true;},
        Instruction::ElementAlias { dst, array, key } => {slot(*dst)?;slot(*array)?;slot(*key)?;if dst==array{return Err(Error::InvalidProgram);}element_domain=true;},
        Instruction::BindGlobal { dst, root } => {
            if !linked || *root>=limits.slots {return Err(Error::InvalidProgram)}
            slot(*dst)?;
        },
        Instruction::BindAlias { dst, src } => { slot(*dst)?; slot(*src)?; },
        Instruction::ObjectNew { dst } => slot(*dst)?,
        Instruction::ErrorExceptionNew{dst,args}=>{
            if !linked{return Err(Error::InvalidProgram);}
            slot(*dst)?;
            for arg in args.iter().flatten(){slot(*arg)?;}
        },
        Instruction::ThrowableNew { dst, args, .. } => {
            slot(*dst)?;
            for arg in args.iter().flatten() { slot(*arg)?; }
        },
        Instruction::Throw { src } => slot(*src)?,
        Instruction::BindClosure{dst,closure,object,scope,..}=>{
            if !linked{return Err(Error::InvalidProgram)}
            slot(*dst)?;slot(*closure)?;slot(*object)?;if let Some(s)=scope{slot(*s)?;}
        },
        Instruction::MissingMethod{receiver,name}=>{
            slot(*receiver)?;
            if !linked || name.len()>MAX_CLASS_NAME || name.len()>limits.string_bytes {return Err(Error::InvalidProgram);}
        },
        Instruction::StaticConstructorFault { message } => {
            if message.as_ref().is_some_and(|message| message.len() > limits.string_bytes) {
                return Err(Error::ResourceLimit);
            }
        },
        Instruction::ResolveStaticMethodName { target, name, names } => {
            slot(*target)?;
            slot(*name)?;
            if target == name { return Err(Error::InvalidProgram); }
            names.validate(limits)?;
        },
        Instruction::StaticCallArityFault => {},
        Instruction::StaticMethodAccess { function } => {
            if !linked { return Err(Error::InvalidProgram); }
            functions.get(*function).ok_or(Error::InvalidFunction)?;
        },
        Instruction::ClassNew {dst,class} => {slot(*dst)?;classes.get(*class).ok_or(Error::InvalidProgram)?;},
        Instruction::InstanceOf { dst, src, target } => {
            slot(*dst)?;
            slot(*src)?;
            if let InstanceType::User(class) = target {
                classes.get(*class).ok_or(Error::InvalidProgram)?;
            }
        },
        Instruction::PropertyUpdateGuard{object,value,name,..}=>{
            if !linked||name.len()>limits.string_bytes{return Err(Error::InvalidProgram)}
            slot(*object)?;slot(*value)?;
        },
        Instruction::ObjectVars{dst,src} | Instruction::GetClass { dst, src } | Instruction::TypeInspect { dst, src, .. } => { slot(*dst)?; slot(*src)?; },
        Instruction::PrintR { dst, src, return_flag } => {
            slot(*dst)?; slot(*src)?;
            if let Some(flag) = return_flag { slot(*flag)?; }
        },
        Instruction::MethodReceiver {dst,src,class}=>{slot(*dst)?;slot(*src)?;if dst==src{return Err(Error::InvalidProgram);}classes.get(*class).ok_or(Error::InvalidProgram)?;},
        Instruction::MethodNamedReceiver { dst, src, name } => {
            slot(*dst)?;
            slot(*src)?;
            if dst == src && !(linked && frame.is_some() && *dst==0) { return Err(Error::InvalidProgram); }
            classes::validate_method_name(name, classes, limits)?;
        },
        Instruction::CloneObject{dst,src,..}=>{
            if !linked || dst==src{return Err(Error::InvalidProgram);}
            slot(*dst)?;slot(*src)?;
        },
        Instruction::CloneCall{dst,args}|Instruction::DebugCall {dst,args} => {
            if !linked || args.len()!=1 || args[0]==*dst {return Err(Error::InvalidProgram);}
            slot(args[0])?;
            slot(*dst)?;
        },
        Instruction::MethodNamedCall { dst, name, args } => {
            slot(*dst)?;
            classes::validate_method_name(name, classes, limits)?;
            if args.is_empty() || args.len() > MAX_ARGS { return Err(Error::ArgumentCount); }
            for a in args { slot(*a)?; }
        },
        Instruction::MethodCall {dst,class,function,args} => {
            slot(*dst)?;classes.get(*class).ok_or(Error::InvalidProgram)?;
            let f=functions.get(*function).ok_or(Error::InvalidFunction)?;
            if args.is_empty() || args.len()!=f.params || args.len()>MAX_ARGS{return Err(Error::ArgumentCount);}
            for a in args {slot(*a)?;}
        },
        Instruction::ComputedRead{dst,object,key,..}=>{if !linked{return Err(Error::InvalidProgram)}slot(*dst)?;slot(*object)?;slot(*key)?;},
        Instruction::PropertyGet { dst, object, name } | Instruction::QuietPropertyGet { dst, object, name, .. } | Instruction::PropertyAlias { dst, object, name } | Instruction::PropertyBind { object, name, src: dst } | Instruction::PropertySet { object, name, src: dst } => {
            slot(*dst)?; slot(*object)?;
            if name.len() > limits.string_bytes { return Err(Error::ResourceLimit); }
        },
        Instruction::PropertyUnset { object, name } => {
            slot(*object)?; if name.len() > limits.string_bytes { return Err(Error::ResourceLimit); }
        },
        Instruction::ExceptionHandler{dst,src}=>{
            if !linked{return Err(Error::InvalidProgram)}
            slot(*dst)?;if let Some(s)=src{slot(*s)?;}
        },
        Instruction::ShutdownRegister{args}=>{
            if !linked||args.is_empty()||args.len()>request::ARGS+1{return Err(Error::InvalidProgram)}
            for s in args{slot(*s)?;}
        },
        Instruction::RequestCall{dst,callable,args}=>{
            if !linked||frame.is_some()||args.len()!=request::ARGS{return Err(Error::InvalidProgram)}
            slot(*dst)?;slot(*callable)?;for s in args{slot(*s)?;}
        },
        Instruction::TrackDestructor{src}=>{if !linked{return Err(Error::InvalidProgram)}slot(*src)?;},
        Instruction::Drain{dst,args,..}=>{
            if !linked||args.len()!=1{return Err(Error::InvalidProgram)}
            slot(*dst)?;slot(args[0])?;
        },
        Instruction::RequestEnd{base}=>{
            if !linked||frame.is_some()||pc+1!=program.len()||pc<2||
                !matches!(program[pc-2],Instruction::RequestCall{..})||
                !matches!(program[pc-1],Instruction::Drain{shutdown:true,..}){return Err(Error::InvalidProgram)}
            slot(base.checked_add(request::ROOTS-1).ok_or(Error::InvalidSlot)?)?;
        },
        Instruction::HandlerSet{dst,src,level,..}=>{
            if !linked{return Err(Error::InvalidProgram)}
            slot(*dst)?;slot(*src)?;slot(*level)?;
        },
        Instruction::HandlerRestore{dst}=>{
            if !linked{return Err(Error::InvalidProgram)}
            slot(*dst)?;
        },
        Instruction::DiagnosticPrepare{base,..}|Instruction::DiagnosticFinish{base}=>{
            if !linked{return Err(Error::InvalidProgram)}
            slot(base.checked_add(7).ok_or(Error::InvalidSlot)?)?;
            if let Instruction::DiagnosticPrepare{src,level,..}=i{
                slot(*src)?;
                if let Some(s)=level{slot(*s)?;}
            }
        },
        Instruction::HandlerCall{dst,callable,args}|Instruction::DynamicCall { dst, callable, args } => {
            if !linked { return Err(Error::InvalidProgram); }
            slot(*dst)?;
            slot(*callable)?;
            if args.len() > MAX_ARGS { return Err(Error::ArgumentCount); }
            for arg in args { slot(*arg)?; }
        },
        Instruction::CreateClosure { dst, function, captures } => {
            if !linked { return Err(Error::InvalidProgram); }
            slot(*dst)?;
            let f = functions.get(*function).ok_or(Error::InvalidFunction)?;
            if f.ref_mask != 0 || captures.len() > MAX_ARGS { return Err(Error::InvalidProgram); }
            for (index, &(src, target, _by_reference)) in captures.iter().enumerate() {
                slot(src)?;
                if target < f.params || target >= f.slots
                    || captures[..index].iter().any(|&(_, previous, _)| previous == target) {
                    return Err(Error::InvalidProgram);
                }
            }
        },
        Instruction::DynamicArrayCall { dst, callable, arguments } => {
            if !linked { return Err(Error::InvalidProgram); }
            slot(*dst)?;
            slot(*callable)?;
            slot(*arguments)?;
        },
        Instruction::Call { dst, function, args } => {
            slot(*dst)?;
            let f = functions.get(*function).ok_or(Error::InvalidFunction)?;
            if args.len() != f.params || args.len() > MAX_ARGS { return Err(Error::ArgumentCount); }
            for a in args { slot(*a)?; }
        },
        Instruction::Const { dst, value } => {
            slot(*dst)?; if !scalar(value) { return Err(Error::UnsupportedValue); }
            if let Value::Bytes(s) = value { if s.len() > limits.string_bytes { return Err(Error::ResourceLimit); } }
        },
        Instruction::DeclareGlobalConstant { name, src } => {
            if !linked || frame.is_some() { return Err(Error::InvalidProgram); }
            slot(*src)?;
            global_constants::static_name(name, limits)?;
        },
        Instruction::ReadGlobalConstant { dst, name, fallback } => {
            if !linked { return Err(Error::InvalidProgram); }
            slot(*dst)?;
            global_constants::static_name(name, limits)?;
            if let Some(fallback) = fallback { global_constants::static_name(fallback, limits)?; }
        },
        Instruction::DefineGlobalConstant { dst, name, value, case_insensitive } => {
            if !linked { return Err(Error::InvalidProgram); }
            slot(*dst)?; slot(*name)?; slot(*value)?;
            if let Some(case_insensitive) = case_insensitive { slot(*case_insensitive)?; }
        },
        Instruction::LookupGlobalConstant { dst, name, .. } => {
            if !linked { return Err(Error::InvalidProgram); }
            slot(*dst)?; slot(*name)?;
        },
        Instruction::MoveTemporary { dst, src } => { slot(*dst)?; slot(*src)?; if dst==src {return Err(Error::InvalidProgram);} },
        Instruction::NullsafeCheck { dst, src } => { slot(*dst)?; slot(*src)?; if dst == src { return Err(Error::InvalidProgram); } },
        Instruction::Copy { dst, src } | Instruction::Cast { dst, src, .. } | Instruction::Unary { dst, src, .. } | Instruction::Truth { dst, src, .. } | Instruction::Presence { dst, src, .. } => { slot(*dst)?; slot(*src)?; },
        Instruction::Binary { dst, left, right, .. } | Instruction::IntDiv { dst, left, right } => { slot(*dst)?; slot(*left)?; slot(*right)?; },
        Instruction::Jump { target: t } => target(*t)?,
        Instruction::JumpIfFalse { src, target: t } => { slot(*src)?; target(*t)?; },
        Instruction::ParentClass{dst,src,handled}=>{
            if !linked || (*handled && src.is_some()) {return Err(Error::InvalidProgram);}
            slot(*dst)?;
            if let Some(src)=src{slot(*src)?;}
        },
        Instruction::LexicalClass{dst,owner}=>{if !linked||*owner>=classes.len(){return Err(Error::InvalidProgram);}slot(*dst)?;},
        Instruction::Relation{dst,src,rhs,..}=>{if !linked{return Err(Error::InvalidProgram);}slot(*dst)?;slot(*src)?;slot(*rhs)?;},
        Instruction::CalledClass{dst}=>{if !linked{return Err(Error::InvalidProgram);}slot(*dst)?;},
        Instruction::PrintTrace{dst,options,limit,..}=>{
            if !linked{return Err(Error::InvalidProgram)}
            slot(*dst)?;for s in [*options,*limit].into_iter().flatten(){slot(s)?;}
        }
        Instruction::FrameArgs{dst,index,count}=>{
            if !linked || (*count && index.is_some()){return Err(Error::InvalidProgram);}
            slot(*dst)?;if let Some(i)=index{slot(*i)?;}
        },
        Instruction::AliasConflict{name,line,..}=>{
            if !linked || frame.is_some() || name.len()>limits.string_bytes || *line==0{return Err(Error::InvalidProgram);}
        },
        Instruction::Deprecation{message}=>{
            if !linked || frame.is_none() || message.len()>limits.string_bytes{return Err(Error::InvalidProgram);}
        },
        Instruction::Silence{begin}=>{
            if !linked{return Err(Error::InvalidProgram)}
            if *begin{silence_depth+=1}
            else{silence_depth=silence_depth.checked_sub(1).ok_or(Error::InvalidProgram)?;}
        },
        Instruction::SpreadCheck{array,key}=>{slot(*array)?;slot(*key)?;},
        Instruction::GcControl{dst,..}=>slot(*dst)?,
        Instruction::Sequence{dst,op,args}=>{
            slot(*dst)?;
            if !op.accepts(args.len()) || args.contains(dst){return Err(Error::InvalidProgram);}
            for &arg in args{slot(arg)?;}
        },
        Instruction::ErrorReporting{dst,src} | Instruction::StringLength { dst, src } | Instruction::Bin2Hex { dst, src } => { slot(*dst)?; slot(*src)?; },
        Instruction::StringRepeat { dst, src, times } => {
            slot(*dst)?;
            slot(*src)?;
            slot(*times)?;
        },
        Instruction::StringCompare { dst, left, right, length, .. } => {
            slot(*dst)?;
            slot(*left)?;
            slot(*right)?;
            if let Some(length) = length { slot(*length)?; }
        },
        Instruction::Interpolate { dst, parts } => {
            slot(*dst)?;
            if parts.is_empty() || parts.len() > MAX_INTERPOLATION_PARTS {
                return Err(Error::InvalidProgram);
            }
            for &part in parts { slot(part)?; }
        },
        Instruction::Terminate { src } | Instruction::Return { src } | Instruction::Emit { src } => slot(*src)?,
        Instruction::VerifyParameter { slot: parameter, name, contract, variadic, by_ref } => {
            slot(*parameter)?;
            let frame = frame.ok_or(Error::InvalidProgram)?;
            if pc >= parameter_entries || *parameter >= frame.params
                || *by_ref != (frame.ref_mask & (1u32 << *parameter) != 0)
                || last_parameter.is_some_and(|last| last >= *parameter)
                || !classes::identifier(name.as_bytes()) || name.len() > limits.string_bytes
                || matches!(contract.kind,ParameterKind::Array|ParameterKind::Object|ParameterKind::Mixed|ParameterKind::True|ParameterKind::False)
                || (contract.kind == ParameterKind::Null && contract.nullable)
                || (*variadic && (*by_ref || *parameter + 1 != frame.params))
            {
                return Err(Error::InvalidProgram);
            }
            last_parameter = Some(*parameter);
        },
        Instruction::VerifyGeneralParameter { slot: parameter, name, contract, variadic } => {
            if !linked { return Err(Error::InvalidProgram); }
            slot(*parameter)?;
            let frame = frame.ok_or(Error::InvalidProgram)?;
            if pc >= parameter_entries || *parameter >= frame.params
                || frame.ref_mask & (1u32 << *parameter) != 0
                || last_parameter.is_some_and(|last| last >= *parameter)
                || !classes::identifier(name.as_bytes()) || name.len() > limits.string_bytes
                || (*variadic && *parameter + 1 != frame.params) {
                return Err(Error::InvalidProgram);
            }
            contract.metadata_cost(limits)?;
            last_parameter = Some(*parameter);
        },
        Instruction::VerifyReturn { src, dst } => {
            slot(*dst)?;
            if let Some(src) = src {
                slot(*src)?;
                if src == dst { return Err(Error::InvalidProgram); }
            }
        },
        Instruction::VarDump { args } => {
            if args.is_empty() || args.len() > MAX_ARGS { return Err(Error::ArgumentCount); }
            for arg in args { slot(*arg)?; }
        },
        Instruction::TryRegion { .. } => has_handlers = true,
        Instruction::FinallyRegion { .. } => { has_finally = true; has_handlers = true; },
        Instruction::Leave { target: to, .. } => { target(*to)?; has_handlers = true; },
        Instruction::FinallyEnd { .. } => has_handlers = true,
        Instruction::UnhandledMatch => {},
        Instruction::MatchFailure { subject } => slot(*subject)?,
        Instruction::ArrayNew { dst } => slot(*dst)?,
        Instruction::IntegerRange { dst, start, end, step } => {
            slot(*dst)?;
            slot(*start)?;
            slot(*end)?;
            if let Some(step) = step { slot(*step)?; }
        },
        Instruction::ArrayGet { dst, array, key } | Instruction::QuietArrayGet { dst, array, key } => { slot(*dst)?; slot(*array)?; slot(*key)?; },
        Instruction::DestructureGet { dst, array, key } => {
            slot(*dst)?; slot(*array)?; slot(*key)?;
            if dst == array || dst == key || array == key { return Err(Error::InvalidProgram); }
        },
        Instruction::DimensionAssign { root, property, parents, key, src, result } => {
            slot(*root)?; slot(*key)?; slot(*src)?;
            if let Some(r)=result {slot(*r)?; if r==root || r==key || r==src || parents.contains(r){return Err(Error::InvalidProgram);}}
            if parents.len() >= crate::array::MAX_ARRAY_DEPTH || property.as_ref().is_some_and(|name| name.len() > limits.string_bytes) { return Err(Error::ResourceLimit); }
            for p in parents { slot(*p)?; }
        },
        Instruction::ArraySet { array, key, src } => { slot(*array)?; slot(*src)?; if let Some(k)=key { slot(*k)?; } },
        Instruction::ArrayPathSet { array, parents, key, src } => {
            slot(*array)?; slot(*src)?;
            if parents.is_empty() || parents.len() >= crate::array::MAX_ARRAY_DEPTH { return Err(Error::ResourceLimit); }
            for p in parents { slot(*p)?; }
            if let Some(k)=key { slot(*k)?; }
        },
        Instruction::ArrayPathUnset { array, keys } => {
            slot(*array)?;
            if keys.len() < 2 || keys.len() > crate::array::MAX_ARRAY_DEPTH { return Err(Error::ResourceLimit); }
            for k in keys { slot(*k)?; }
        },
        Instruction::PropertyArraySet { object, name, parents, key, src } => {
            slot(*object)?; slot(*src)?;
            if name.len() > limits.string_bytes || parents.len() >= crate::array::MAX_ARRAY_DEPTH { return Err(Error::ResourceLimit); }
            for p in parents { slot(*p)?; }
            if let Some(k)=key { slot(*k)?; }
        },
        Instruction::PropertyArrayUnset { object, name, keys } => {
            slot(*object)?;
            if name.len() > limits.string_bytes || keys.is_empty() || keys.len() > crate::array::MAX_ARRAY_DEPTH { return Err(Error::ResourceLimit); }
            for k in keys { slot(*k)?; }
        },
        Instruction::ArrayCount { dst, array } => { slot(*dst)?; slot(*array)?; },
        Instruction::Clear { slot: s } => slot(*s)?,
        Instruction::LiveEdit{array,cursor,edit}=>{
            slot(*array)?;slot(*cursor)?;
            let check=|s:usize| if s==*array || s==*cursor{Err(Error::InvalidProgram)}else{slot(s)};
            match edit{
                LiveEdit::Set(key,src)=>{if let Some(k)=key{check(*k)?;}check(*src)?;},
                LiveEdit::Remove(k)|LiveEdit::Snapshot(k)=>check(*k)?
            }
            element_domain=true;
        },
        Instruction::ArrayUnset { array, key } => { slot(*array)?; slot(*key)?; },
        Instruction::ForeachRefStart{array,cursor}=>{
            slot(*array)?;slot(*cursor)?;if array==cursor{return Err(Error::InvalidProgram);}element_domain=true;
        },
        Instruction::ForeachRefNext{array,cursor,key,value,end}=>{
            slot(*array)?;slot(*cursor)?;slot(*value)?;target(*end)?;
            if array==cursor||array==value||cursor==value{return Err(Error::InvalidProgram);}
            if let Some(k)=key{slot(*k)?;if k==array||k==cursor||k==value{return Err(Error::InvalidProgram);}}
            element_domain=true;
        },
        Instruction::ForeachRefEnd{cursor}=>{slot(*cursor)?;element_domain=true;},
        Instruction::ForeachValueStart{array,snapshot,cursor}=>{
            slot(*array)?;slot(*snapshot)?;slot(*cursor)?;
            if array==snapshot||array==cursor||snapshot==cursor{return Err(Error::InvalidProgram);}
            element_domain=true;
        },
        Instruction::ForeachValueNext{snapshot,cursor,key,value,end}=>{
            slot(*snapshot)?;slot(*cursor)?;slot(*value)?;target(*end)?;
            if snapshot==cursor||snapshot==value||cursor==value{return Err(Error::InvalidProgram);}
            if let Some(k)=key{slot(*k)?;if k==snapshot||k==cursor||k==value{return Err(Error::InvalidProgram);}}
            element_domain=true;
        },
        Instruction::ForeachValueEnd{snapshot,cursor}=>{
            slot(*snapshot)?;slot(*cursor)?;if snapshot==cursor{return Err(Error::InvalidProgram);}element_domain=true;
        },
        Instruction::ForeachNext { snapshot, cursor, key, value, end } => {
            slot(*snapshot)?; slot(*cursor)?; slot(*value)?; target(*end)?;
            if snapshot == cursor || snapshot == value || cursor == value { return Err(Error::InvalidProgram); }
            if let Some(k)=key { slot(*k)?; if k==snapshot || k==cursor { return Err(Error::InvalidProgram); } }
        },
    }}
    if silence_depth!=0{return Err(Error::InvalidProgram)}
    if has_handlers { exceptions::validate(program, slots)?; }
    Ok((element_domain, has_handlers, has_finally))
}
fn read_raw<'a>(heap: &'a Heap, slots: &'a PackedValues, i: usize) -> Result<&'a Value, Error> {
    let v=slots.get(i).ok_or(Error::InvalidSlot)?;
    Ok(if matches!(v,Value::Reference(_)) { heap.dereference(v)? } else { v })
}
fn read<'a>(heap: &'a Heap, slots: &'a PackedValues, i: usize) -> Result<&'a Value, Error> {
    let v=read_raw(heap,slots,i)?;
    match v { Value::Undefined => Err(Error::UndefinedSlot), v => Ok(v) }
}
#[inline(always)]
fn read_with_diagnostics<'a>(
    heap: &'a Heap, slots: &'a PackedValues, slot: usize,
    source: Option<&trace::Source<'_>>, body: Option<usize>, pc: usize,
    output: &mut Vec<u8>, limit: usize,
) -> Result<&'a Value, Error> {
    let value = read_raw(heap, slots, slot)?;
    if !matches!(value, Value::Undefined) { return Ok(value); }
    let source = *source.ok_or(Error::UndefinedSlot)?;
    diagnostics::Context { source, body, pc }.undefined(slot, output, limit)?;
    Ok(&Value::Null)
}

fn replace(slots: &mut PackedValues, i: usize, v: Value) -> Result<(), Error> {
    slots.replace(i, v).map(|_| ()).map_err(|(e,_)| Error::Data(e))
}
// Only explicit binding transitions enter this path. Ordinary value writes
// do not create reference locations (element bindings are explicit too).
fn replace_binding(heap: &mut Heap, slots: &mut PackedValues, bindings: &mut usize, i: usize, v: Value, element_domain:bool) -> Result<(), Error> {
    let target = slots.get_mut(i).ok_or(Error::InvalidSlot)?;
    let old = binding(target);
    let new = binding(&v);
    let next_count = match (old, new) {
        (None, Some(_)) => bindings.checked_add(1).ok_or(Error::ResourceLimit)?,
        (Some(_), None) => bindings.checked_sub(1).ok_or(Error::InvalidProgram)?,
        _ => *bindings,
    };
    if old.is_some() || new.is_some() { heap.transition_direct_link(BindingKind::Register, old, new)?; }
    *target = v;
    *bindings = next_count;
    if element_domain && old!=new {if let Some(id)=old{heap.release_flat_vm_table_if_unbound(id)?;}}
    Ok(())
}
// Frame slots are owned by this execution. Release before restoring the caller;
// no scan on frames that never acquired a direct binding.
fn release_frame_bindings(heap: &mut Heap, slots: &PackedValues, bindings: usize, element_domain:bool) -> Result<(), Error> {
    if bindings == 0 { return Ok(()); }
    let mut remaining = bindings;
    for value in slots.as_slice() {
        if let Some(id) = binding(value) {
            remaining = remaining.checked_sub(1).ok_or(Error::InvalidProgram)?;
            heap.transition_direct_link(BindingKind::Register, Some(id), None)?;
            if element_domain{heap.release_flat_vm_table_if_unbound(id)?;}
        }
    }
    if remaining != 0 { return Err(Error::InvalidProgram); }
    Ok(())
}
fn write(heap: &mut Heap, slots: &mut PackedValues, i: usize, v: Value) -> Result<(), Error> {
    if let Value::Reference(id)=slots.get(i).ok_or(Error::InvalidSlot)? {
        // No alias chains; arrays are COW values.
        if !compound_value(&v) { return Err(Error::UnsupportedValue); }
        heap.assign_reference(*id,&v)?;
        Ok(())
    } else { replace(slots,i,v) }
}
// Table-producing writes in the closed domain cannot change the payload class
// of a reference cell. Transfer an already checked table owner, without
// rescanning its scalar element graph or copying the heap.
fn write_table_value(heap:&mut Heap,slots:&mut PackedValues,i:usize,v:Value,element_domain:bool)->Result<(),Error>{
    if element_domain && matches!(&v,Value::Array(_)) {
        if let Some(Value::Reference(id))=slots.get(i){
            let target=heap.reference_value_mut(*id)?;
            if !matches!(target,Value::Array(_)){return Err(Error::InvalidProgram);}
            *target=v;return Ok(());
        }
    }
    write(heap,slots,i,v)
}
fn mutable_target<'a>(heap: &'a mut Heap, slots: &'a mut PackedValues, i: usize) -> Result<&'a mut Value, Error> {
    let target=slots.get_mut(i).ok_or(Error::InvalidSlot)?;
    if let Value::Reference(id)=target { return Ok(heap.reference_value_mut(*id)?); }
    Ok(target)
}
// Rebuild only the selected path; publish a child after its write succeeds.
fn empty_array(mode: ArrayMode) -> PhpArray {
    match mode { ArrayMode::Contiguous => PhpArray::new(ARRAY_ENTRIES), ArrayMode::Segmented => PhpArray::new_segmented(ARRAY_ENTRIES) }
}
fn set_path(a: &mut PhpArray, parents: &[ArrayKey], key: Option<ArrayKey>, mut v: Value, mode: ArrayMode) -> Result<(), Error> {
    if !parents.is_empty() {
        if let Some(k) = &key {
            if a.try_replace_scalar_path(parents, k, &mut v) { return Ok(()); }
        }
    }
    set_path_rebuild(a, parents, key, v, mode)
}
fn set_path_rebuild(a: &mut PhpArray, parents: &[ArrayKey], key: Option<ArrayKey>, v: Value, mode: ArrayMode) -> Result<(), Error> {
    if let Some((first,rest))=parents.split_first() {
        let mut child=match a.get(first) {
            Some(Value::Bytes(_)) if rest.is_empty() && key.is_none() => return Err(Error::StringAppend),
            Some(Value::Array(child)) => child.share(),
            None | Some(Value::Null) => empty_array(mode),
            _ => return Err(Error::UnsupportedOperands),
        };
        set_path_rebuild(&mut child,rest,key,v,mode)?;
        a.set(first.clone(),Value::Array(child)).map_err(|(e,_)|Error::Data(e))?;
    } else if let Some(k)=key { a.set(k,v).map_err(|(e,_)|Error::Data(e))?; }
    else { a.append(v).map_err(|(e,_)|Error::Data(e))?; }
    Ok(())
}
fn set_array_value(target: &mut Value, parents: &[ArrayKey], key: Option<ArrayKey>, v: Value, mode: ArrayMode) -> Result<(), Error> {
    match target {
        Value::Array(a) => set_path(a,parents,key,v,mode),
        Value::Bytes(_) if parents.is_empty() && key.is_none() => Err(Error::StringAppend),
        Value::Undefined | Value::Null => {
            let mut a=empty_array(mode);
            set_path(&mut a,parents,key,v,mode)?;
            *target=Value::Array(a); Ok(())
        },
        _ => Err(Error::UnsupportedOperands),
    }
}
// Missing/null ancestors are a no-op; rebuild a path only when something was removed.
fn unset_path(a: &mut PhpArray, keys: &[ArrayKey]) -> Result<bool, Error> {
    if let Some((key, parents)) = keys.split_last() {
        if !parents.is_empty() {
            if let Some(result) = a.try_remove_scalar_path(parents, key) { return Ok(result?); }
        }
    }
    unset_path_rebuild(a, keys)
}
fn unset_path_rebuild(a: &mut PhpArray, keys: &[ArrayKey]) -> Result<bool, Error> {
    let (first,rest)=keys.split_first().ok_or(Error::InvalidProgram)?;
    if rest.is_empty() { return Ok(a.remove(first)?.is_some()); }
    let mut child=match a.get(first) {
        Some(Value::Array(child)) => child.share(),
        None | Some(Value::Null) => return Ok(false),
        _ => return Err(Error::UnsupportedOperands),
    };
    if !unset_path_rebuild(&mut child,rest)? { return Ok(false); }
    a.set(first.clone(),Value::Array(child)).map_err(|(e,_)|Error::Data(e))?;
    Ok(true)
}
fn unset_array_value(target: &mut Value, keys: &[ArrayKey]) -> Result<(), Error> {
    match target {
        Value::Array(a) => { unset_path(a,keys)?; Ok(()) },
        Value::Null | Value::Undefined => Ok(()),
        _ => Err(Error::UnsupportedOperands),
    }
}
fn read_keys(heap: &Heap, slots: &PackedValues, keys: &[usize]) -> Result<Vec<ArrayKey>,Error> {
    let mut path=Vec::new();
    path.try_reserve_exact(keys.len()).map_err(|_|Error::Data(DataError::AllocationFailed))?;
    for k in keys { path.push(array_key(read(heap,slots,*k)?)?); }
    Ok(path)
}
fn object_snapshot(heap:&Heap,id:crate::ObjectId,source:Option<trace::Source<'_>>,body:Option<usize>,ancestors:&[u64],mode:ArrayMode)->Result<PhpArray,Error>{
    if heap.closure_function(id)?.is_some(){return Ok(empty_array(mode))}
    let (tag,fields)=heap.comparison_fields(id)?;
    if ThrowableClass::from_tag(tag).is_some(){return Err(Error::UnsupportedOperands)}
    let scope=class_authority::scope(source,body);
    let info=usize::from(tag).checked_sub(1).and_then(|index|source.and_then(|s|s.layout.authority.types.get(index)));
    let mut result=empty_array(mode);
    for (i,(name,field)) in fields.iter().enumerate(){
        heap.charge_class_work(1+name.len())?;
        if info.and_then(|t|t.fields.get(i)).is_some_and(|f|!f.permits(scope,ancestors)){continue}
        let value=heap.dereference(field)?;
        if matches!(value,Value::Undefined){continue}
        let bytes=name.as_bytes();
        let key=if tag==0 && bytes.first()==Some(&0){
            bytes[1..].iter().position(|&b|b==0).map_or(bytes,|p|&bytes[p+2..])
        }else{bytes};
        // An accessible private declaration takes precedence over any
        // later declaration with the same spelling in a descendant.
        let key=ArrayKey::property(key);
        if info.is_some_and(|t| !t.fields.is_empty()) && result.get(&key).is_some() {continue}
        result.set(key,value.share()).map_err(|(error,_)|Error::Data(error))?;
    }
    Ok(result)
}
fn array_key(v: &Value) -> Result<ArrayKey, Error> {
    match v {
        Value::Int(n) => Ok(ArrayKey::int(*n)),
        Value::Bytes(b) => Ok(ArrayKey::bytes(b.as_bytes())),
        Value::Bool(b) => Ok(ArrayKey::int(i64::from(*b))),
        Value::Null => Ok(ArrayKey::bytes(b"")),
        _ => Err(Error::InvalidArrayKey),
    }
}
/// Run one isolated frame. Instruction fuel is not a CPU/time/global allocation budget.
pub fn execute(program: &[Instruction], count: usize, limits: Limits) -> Result<Value, Error> {
    execute_with_output(program, count, limits, 0).map(|(v, _)| v)
}
/// Buffer scalar echo output with an explicit logical byte limit.
pub fn execute_with_output(program: &[Instruction], count: usize, limits: Limits, output_limit: usize) -> Result<(Value, Vec<u8>), Error> {
    execute_with_array_mode(program, count, limits, output_limit, ArrayMode::Contiguous)
}
/// Select array representation explicitly; no automatic prediction.
pub fn execute_with_array_mode(program: &[Instruction], count: usize, limits: Limits, output_limit: usize, mode: ArrayMode) -> Result<(Value, Vec<u8>), Error> {
    execute_module(program, count, &[], limits, output_limit, mode)
}
fn new_slots(count: usize) -> Result<PackedValues, Error> {
    Ok(PackedValues::undefined_slots(count)?)
}
#[derive(Clone,Copy,PartialEq,Eq)]
enum MagicAccess { Get, Isset, Set, Unset }

struct MagicRead {
    receiver: crate::ObjectId,
    name: ByteString,
    access: MagicAccess,
    field: Option<class_authority::Field>,
    function: usize,
}
struct SavedFrame<'a> { magic_read: Option<MagicRead>, clone_written:u64, request_argc: usize, slots: PackedValues, bindings: usize, code: &'a [Instruction], resume: usize, dst: usize, method: bool, finally: bool, trace_body: Option<usize>, closure: Option<crate::ObjectId> }

// Arrays with identity-bearing entries are roots too; scalar-only arrays need no trace.
#[cold]
#[inline(never)]
fn collect_at_pressure(
    heap: &mut Heap, slots: &PackedValues, stack: &[SavedFrame<'_>], active_slots: usize,
    next_gc: &mut usize, remaining: &mut usize, suspended: &[Continuation<'_>],
    active_closure: Option<crate::ObjectId>, extra: &[Option<&Value>],
) -> Result<(), Error> {
    if *next_gc==usize::MAX{return Ok(())}
    // Executing closures remain strong roots even if their call-operand
    // temporary has already been cleared. Suspended callers retain their own
    // active closure identity independently of their live registers.
    let mut closure_roots = Vec::new();
    crate::memory::reserve(&mut closure_roots,
        stack.len().checked_add(usize::from(active_closure.is_some())).ok_or(Error::ResourceLimit)?,
        MAX_CALL_DEPTH + 1)?;
    for id in stack.iter().filter_map(|frame| frame.closure) {
        closure_roots.push(Value::Object(id));
    }
    if let Some(id) = active_closure { closure_roots.push(Value::Object(id)); }
    // Charge logical scan work for every active register and heap slot (trace and sweep).
    let scan = heap.slot_span().checked_mul(2)
        .and_then(|n| n.checked_add(active_slots))
        .and_then(|n| n.checked_add(suspended.len()))
        .and_then(|n| n.checked_add(extra.len()))
        .and_then(|n| n.checked_add(closure_roots.len())).ok_or(Error::ResourceLimit)?;
    *remaining = remaining.checked_sub(scan).ok_or(Error::ResourceLimit)?;
    let mut roots = Vec::new();
    let candidates = stack.iter().flat_map(|f| f.slots.as_slice().iter()).chain(slots.as_slice().iter())
        .chain(suspended.iter().filter_map(Continuation::root))
        .chain(extra.iter().filter_map(|root| *root))
        .chain(closure_roots.iter());
    for v in candidates {
        if matches!(v, Value::Object(_) | Value::Reference(_)) || matches!(v,Value::Array(a) if a.has_identity_edges()) {
            crate::memory::reserve(&mut roots,1,MAX_ACTIVE_SLOTS + exceptions::MAX_CONTINUATIONS + 2)?;
            roots.push(v);
        }
    }
    let collected = heap.collect_with_roots(&roots)?;
    *remaining = remaining.checked_sub(collected.visited_values).ok_or(Error::ResourceLimit)?;
    *next_gc = heap.live_slots().saturating_add(GC_INTERVAL).min(MAX_IDENTITY_NODES);
    Ok(())
}
/// Explicit VM frame stack. All frames share instruction fuel and output limits.
pub fn execute_module<'a>(program: &'a [Instruction], count: usize, functions: &'a [Function], limits: Limits, output_limit: usize, mode: ArrayMode) -> Result<(Value, Vec<u8>), Error> {
    execute_class_module(program,count,functions,&[],limits,output_limit,mode)
}
/// Execute raw IR with immutable module-local class descriptors. The old entry
/// points accept no class metadata and therefore reject ClassNew/MethodCall.
pub fn execute_class_module<'a>(
    program: &'a [Instruction], count: usize, functions: &'a [Function], classes: &[Class],
    limits: Limits, output_limit: usize, mode: ArrayMode,
) -> Result<(Value, Vec<u8>), Error> {
    let ExecutionOutcome { result, output } =
        execute_capturing_output(program, count, functions, classes, limits, output_limit, mode);
    Ok((result?, output))
}

/// The terminal result and the bytes committed to the VM output buffer.
/// Validation failures have empty output. An execution failure preserves prior writes.
#[derive(Debug)]
pub struct ExecutionOutcome {
    pub result: Result<Value, Error>,
    pub output: Vec<u8>,
}

pub(crate) fn execute_capturing_output<'a>(
    program: &'a [Instruction], count: usize, functions: &'a [Function], classes: &[Class],
    limits: Limits, output_limit: usize, mode: ArrayMode,
) -> ExecutionOutcome {
    let mut output = Vec::new();
    let result = execute_into(program, count, functions, classes, limits, output_limit, mode, &mut output, None, &mut None, &[]);
    ExecutionOutcome { result, output }
}

pub(crate) fn execute_source(
    program: &[Instruction], count: usize, functions: &[Function], classes: &[Class],
    parents: &[Option<usize>], limits: Limits, output_limit: usize, mode: ArrayMode,
    source: trace::Source<'_>, deprecations: &[(u32, &[u8])],
) -> (ExecutionOutcome, Option<Vec<u8>>) {
    let mut output = Vec::new();
    if source.settings.is_some_and(|s| s.displays(crate::ini::Settings::E_DEPRECATED)) {
        for &(line, message) in deprecations {
            if let Err(error) = diagnostics::render_at(&mut output, output_limit, source.file, line, b"\nDeprecated: ", &[message]) {
                return (ExecutionOutcome { result: Err(error), output }, None);
            }
        }
    }
    let mut fatal = None;
    let result = execute_into(
        program, count, functions, classes, limits, output_limit, mode, &mut output, Some(source), &mut fatal, parents,
    );
    (ExecutionOutcome { result, output }, fatal)
}

fn execute_into<'a>(
    mut program: &'a [Instruction], count: usize, functions: &'a [Function], classes: &[Class],
    limits: Limits, output_limit: usize, mode: ArrayMode, output: &mut Vec<u8>,
    source: Option<trace::Source<'_>>, fatal: &mut Option<Vec<u8>>, parents: &[Option<usize>],
) -> Result<Value, Error> {
    if functions.len() > MAX_FUNCTIONS || classes.len()>MAX_CLASSES || count > MAX_ACTIVE_SLOTS { return Err(Error::ResourceLimit); }
    let (mut element_domain, mut has_handlers, mut active_finally) = validate(program, count, limits, functions, classes, None,source.is_some())?;
    let mut function_finally = [false; MAX_FUNCTIONS];
    let mut total = program.len();
    for (id, f) in functions.iter().enumerate() {
        if f.params > f.slots || f.params > MAX_ARGS { return Err(Error::InvalidProgram); }
        if f.params < MAX_ARGS && (f.ref_mask >> f.params) != 0 { return Err(Error::InvalidProgram); }
        total = total.checked_add(f.code.len()).ok_or(Error::ResourceLimit)?;
        if total > limits.instructions { return Err(Error::ResourceLimit); }
        let (elements, handlers, finalizers) = validate(&f.code, f.slots, limits, functions, classes, Some(f),source.is_some())?;
        element_domain |= elements;
        has_handlers |= handlers;
        function_finally[id] = finalizers;
    }
    global_constants::validate_module(program, functions, source, limits)?;
    let mut class_costs = [0usize; MAX_CLASSES];
    let mut ancestors = [0u64; MAX_CLASSES];
    if let Some(source) = source {
        parameters::validate_general_source(functions, &source.layout.bodies, limits)?;
        callback_arguments::validate_metadata(functions, &source.layout.bodies, limits)?;
    }
    if !classes.is_empty() {
        if element_domain{return Err(Error::InvalidProgram);}
        if let Some(source)=source { class_authority::validate(&source.layout.authority,classes,parents,functions,&source.layout.bodies,limits)?; }
        classes::validate_classes(program, functions, classes, parents, limits,source.is_some())?;
        for (class, descriptor) in classes.iter().enumerate() {
            class_costs[class] = classes::instance_cost(descriptor, limits,source.is_some())?;
            let inherited = parents.get(class).copied().flatten().map_or(0, |parent| ancestors[parent]);
            let interfaces=source.and_then(|s|s.layout.authority.types.get(class)).map_or(0,|t|t.interfaces);
            ancestors[class] = inherited | (1u64 << class) | interfaces;
        }
    }
    let accepts_receiver = |declared: usize, tag: u16| -> bool {
        // User tags start at one. Builtin tags cannot index the ancestry table.
        let index = usize::from(tag.wrapping_sub(1));
        ancestors.get(index).is_some_and(|mask| mask & (1u64 << declared) != 0)
    };
    if let Some(source)=source { class_authority::validate_static_access(program,functions,&source.layout.bodies)?; }
    let mut builtin_names = [const { None }; 1 + ThrowableClass::BUILTINS.len()];
    let nested_domain=element_domain && element_alias::has_nested_paths(program,functions);
    let mut request=request::State::new(program);
    has_handlers|=request.start.is_some();
    if has_handlers && element_domain { return Err(Error::InvalidProgram); }
    if element_domain {let mut work=element_alias::MAX_ANALYSIS_WORK;let _=element_alias::validate_module_domain(program,count,None,functions,None,false,&mut work)?;}
    let mut suppression=diagnostics::Suppression::default();
    let mut warning_source = source.filter(|source| source.settings.is_some());
    let compact = if functions.is_empty() {
        numeric::eligible(program)
    } else {
        classes.is_empty() && numeric::leaf::accepts(program, count, functions)
    };
    if compact {
        let mut fault_site = None;
        let result = if let Some(source) = warning_source {
            numeric::execute(program, count, functions, limits, output_limit, output, &mut fault_site, numeric::WithWarnings(source))
        } else {
            numeric::execute(program, count, functions, limits, output_limit, output, &mut fault_site, numeric::Strict)
        };
        if let (Err(error), Some((pc, subject)), Some(source)) = (&result, fault_site, source.filter(|source| source.php_fatal)) {
            if let Some(fault) = ArithmeticFault::from_error(*error) {
                *fatal = Some(trace::numeric_fatal(fault.class(), fault.message().as_bytes(), source, pc)?);
            } else if let Some(subject) = subject {
                let message = trace::match_message(&subject, None, None, &[])?;
                *fatal = Some(trace::numeric_fatal(ThrowableClass::UnhandledMatchError, message.as_bytes(), source, pc)?);
            }
        }
        return result;
    }
    let mut heap = Heap::new(MAX_IDENTITY_NODES,MAX_OBJECT_FIELDS,GC_TRACE_LIMIT);
    // Shared by all frames of this request, never by separate executions.
    // Registered values have no object/reference edges and need no heap roots.
    let mut global_constants = global_constants::Registry::new();
    let mut reclaim_objects=false;
    let mut method_allocations=false;
    let mut next_gc = GC_INTERVAL;
    let mut gc_remaining = GC_TOTAL_WORK;
    let mut element_remaining = element_alias::TOTAL_WORK;
    let mut comparison_remaining = strict_array::TOTAL_WORK;
    let mut string_operation_remaining = string_operation_work::TOTAL_WORK;
    let mut string_update_remaining = string_increment::TOTAL_WORK;
    let mut array_union_remaining = array_union::TOTAL_WORK;
    // A single opcode can materialize many entries. Bound that bulk work
    // across calls and frames independently of the ordinary dispatch fuel.
    let mut range_remaining = limits.steps;
    let mut cast_remaining = scalar_cast::TOTAL_WORK;
    let mut exception_remaining = exceptions::TOTAL_WORK;
    let mut trace_remaining = trace::TRACE_WORK;
    let mut main_trace_string = None;
    let mut trace_body = None;
    let php_fatal = source.is_some_and(|source| source.php_fatal);
    let file = source.map_or(b"".as_slice(), |source| source.file);
    let mut throwable_file = trace::FileString::new(file, limits.string_bytes);
    let mut slots = new_slots(count)?;
    let mut bindings = 0usize;
    let mut stack: Vec<SavedFrame<'a>> = Vec::new();
    let mut frame_storage = FrameStorage::default();
    let mut active_slots = count;
    let mut pc = 0;
    let mut user_handlers=handlers::Handlers::default();
    let mut active_method=false;
    let mut active_closure: Option<crate::ObjectId> = None;
    let mut suspended = Vec::new();
    let mut magic_result: Option<(MagicRead,Value)> = None;
    let mut show_warnings = warning_source.and_then(|source| source.settings)
        .is_some_and(|settings| settings.displays(crate::ini::Settings::E_WARNING));

    macro_rules! complete_return {
        ($label:lifetime, $value:expr) => {{
            let result = $value;
            // PHP's by-value use($v) capture is initialized once when the
            // Closure is created, then copied into *each invocation frame*.
            // Local assignments do not change that captured snapshot. In
            // contrast, use(&$v) writes through a shared heap ReferenceId.
            // Therefore neither path commits register values at frame exit.
            // Consume the debug view while both frames and their heap roots
            // are live. Never publish the method-local table to the caller.
            let result = if active_method && stack.last().is_some_and(|frame|
                matches!(frame.code.get(frame.resume.wrapping_sub(1)),Some(Instruction::DebugCall{..}))) {
                let frame=stack.last().ok_or(Error::InvalidProgram)?;
                let context=source.ok_or(Error::InvalidProgram)?;
                let Value::Object(id)=read(&heap,&slots,0)? else{return Err(Error::InvalidProgram)};
                let view=match &result {
                    Value::Array(table)=>Some(table),
                    Value::Null=>None,
                    _=>{
                        if php_fatal {
                            let line=trace::site(context.layout,frame.trace_body,frame.resume-1).ok_or(Error::InvalidProgram)?.line;
                            let mut bytes=Vec::new();
                            diagnostics::render_at(&mut bytes,output_limit,context.file,line,b"\nFatal error: ",&[b"__debuginfo() must return an array"])?;
                            *fatal=Some(bytes);
                        }
                        return Err(Error::UnsupportedValue);
                    }
                };
                var_dump::debug_view(output,*id,view,output_limit,&heap,context.layout,classes)?;
                Value::Null
            } else {result};
            if active_method && !(source.is_some() && compound_value(&result)) && !scalar_or_closure(&heap, &result)? { return Err(Error::UnsupportedValue); }
            if let Some(frame) = stack.pop() {
                if frame.method && !(source.is_some() && compound_value(&result)) && !scalar_or_closure(&heap, &result)? { return Err(Error::UnsupportedValue); }
                active_method = frame.method;
                active_closure = frame.closure;
                active_finally = frame.finally;
                trace_body = frame.trace_body;
                release_frame_bindings(&mut heap, &slots, bindings, element_domain)?;
                active_slots = active_slots.checked_sub(slots.len()).ok_or(Error::InvalidProgram)?;
                let finished = std::mem::replace(&mut slots, frame.slots);
                frame_storage.recycle(finished);
                bindings = frame.bindings;
                program = frame.code;
                pc = frame.resume;
                if let Some(read)=frame.magic_read {
                    if matches!(read.access,MagicAccess::Set|MagicAccess::Unset){continue $label;}
                    magic_result=Some((read,result));
                    pc=pc.checked_sub(1).ok_or(Error::InvalidTarget)?;
                    continue $label;
                }
                if request.start.is_some() && matches!(program.get(pc.wrapping_sub(1)),Some(Instruction::Drain{..}|Instruction::RequestCall{..})){
                    pc-=1;
                    continue $label;
                }
                write_table_value(&mut heap, &mut slots, frame.dst, result, element_domain)?;
                // The implicit clone handler has returned. Its local objects
                // (including caught exceptions) die before the caller releases
                // the clone. Trace all roots to preserve escaped aliases.
                if matches!(program.get(pc.wrapping_sub(1)),Some(Instruction::CloneCall{..})) {
                    collect_at_pressure(&mut heap,&slots,&stack,active_slots,&mut next_gc,&mut gc_remaining,&suspended,active_closure,&[])?;
                    reclaim_objects=false;
                }
                continue $label;
            }
            // Execution-local identities cannot reach the external caller.
            if matches!(result, Value::Object(_)) || matches!(&result, Value::Array(a) if a.has_identity_edges()) {
                return Err(Error::UnsupportedValue);
            }
            if let Some(start)=request.start{

                replace(&mut slots,request.base,result)?;
                pc=start;
                continue $label;
            }
            return Ok(result);
        }};
    }

    macro_rules! route_exit {
        ($label:lifetime, $action:expr, $before:expr) => {{
            let action = $action;
            let resume_before = $before;
            let depth_before=stack.len();
            let exit = Unwind {
                program: &mut program, slots: &mut slots, stack: &mut stack, suspended: &mut suspended,
                bindings: &mut bindings, active_slots: &mut active_slots, active_method: &mut active_method,
                active_closure: &mut active_closure,
                active_finally: &mut active_finally, trace_body: &mut trace_body,
                request_hooks:request.start.is_some(),php_fatal, file, fatal, trace_work: &mut trace_remaining,
                heap: &mut heap, frame_storage: &mut frame_storage, next_gc: &mut next_gc,
                gc_remaining: &mut gc_remaining, work: &mut exception_remaining,
            }.route(action, pc, resume_before)?;
            if !suppression.is_empty() {
                suppression.unwind(stack.len(),&mut warning_source,&mut show_warnings)?;
            }
            reclaim_objects |= stack.len()<depth_before && method_allocations;
            match exit {
                Exit::Next(target) => { pc = target; continue $label; },
                Exit::Return(value) => complete_return!($label, value),
                Exit::Uncaught(id,terminal)=>{
                    if !request.uncaught(&mut slots,id)? {
                        if request.shutdown { request.stop_queue(); }
                        if !php_fatal{return Err(terminal)}
                        if warning_source.and_then(|s|s.settings).is_none_or(|s|s.displays(crate::ini::Settings::E_ERROR)){
                            let bytes=trace::render(&heap,id,file,true,output_limit,&mut trace_remaining)?;
                            append_output(output,&bytes,output_limit)?;
                        }
                        request.status=255;
                    }
                    pc=request.start.ok_or(Error::InvalidProgram)?;
                    continue $label;
                }
            }
        }};
    }

    let mut empty_offset_value: Option<ByteString> = None;
    let mut offset_reads = string_offset::ReadCache::new();
    // Context is evaluated at the actual read, after any preceding operand effects.
    macro_rules! read_value {
        ($slot:expr) => {
            read_with_diagnostics(&heap, &slots, $slot, warning_source.as_ref(), trace_body, pc, output, output_limit)
        };
    }

    macro_rules! route_exception {
        ($label:lifetime, $raised:expr, $builtin:expr) => {{
            let mut raised = $raised;
            if !has_handlers && !php_fatal { return Err(raised.terminal()); }
            if let (Some(trace), Some(source)) = (raised.trace_slot(), source) {
                *trace = Some(trace::capture(source, trace::Active { body: trace_body, pc, slots: &slots },
                    &stack, &heap, $builtin, &mut trace_remaining)?);
            }
            route_exit!($label, Action::Raise(raised), pc);
        }};
    }

    // The offset is checked before a writable table is acquired. A caught
    // TypeError must not commit a bucket or separate the destination.
    macro_rules! string_index {
        ($number:expr) => {{
            if let Some(source) = warning_source.filter(|_|show_warnings) {
                diagnostics::Context { source, body: trace_body, pc }
                    .warning(output, output_limit, &[b"String offset cast occurred"])?;
            }
            Value::Int(integer_coercion::native_integer($number))
        }};
    }
    macro_rules! float_offset {
        ($number:expr) => {{
            let number = $number;
            let original = Value::Float(number);
            let index = integer_coercion::native_integer(number);
            if integer_coercion::exact_float(number).is_err() {
                if let Some(source) = warning_source {
                    diagnostics::Context { source, body: trace_body, pc }
                        .integer_precision_loss(&original, number, output, output_limit)?;
                }
            }
            index
        }};
    }
    macro_rules! offset_key {
        ($label:lifetime,$value:expr,$prefix:expr,$suffix:expr) => {{
            let raw=$value;
            if matches!(raw,Value::Array(_)|Value::Object(_)) && (php_fatal || has_handlers) {
                let name=match raw {
                    Value::Object(id)=>trace::object_name(&heap,*id,source.map(|s|s.layout),classes)?,
                    _=>b"array".as_slice(),
                };
                let message=ByteString::from_slices(&[$prefix,name,$suffix],limits.string_bytes,limits.string_bytes)?;
                route_exception!($label,Raised::Described{class:ThrowableClass::TypeError,terminal:Error::UncaughtThrown(ThrowableClass::TypeError),message,trace:None},None);
            }
            match raw {
                Value::Float(number) if source.is_some_and(|s|s.settings.is_some()) =>
                    ArrayKey::int(float_offset!(*number)),
                _ => array_key(raw)?,
            }
        }};
    }
    macro_rules! object_offset {
        ($label:lifetime,$id:expr) => {{
            if !php_fatal && !has_handlers {return Err(Error::UnsupportedOperands);}
            let name=trace::object_name(&heap,*$id,source.map(|s|s.layout),classes)?;
            let message=ByteString::from_slices(&[b"Cannot use object of type ",name,b" as array"],limits.string_bytes,limits.string_bytes)?;
            route_exception!($label,Raised::Described{class:ThrowableClass::Error,terminal:Error::UncaughtThrown(ThrowableClass::Error),message,trace:None},None);
        }};
    }
    macro_rules! constant_name_argument {
        ($label:lifetime, $function:expr, $parameter:expr, $value:expr, $arguments:expr) => {{
            let value = $value;
            if matches!(value, Value::Array(_)) {
                let message = global_constants.message(
                    &[$function, b"(): Argument #1 ($", $parameter, b") must be of type string, array given"], limits,
                )?;
                route_exception!($label, Raised::Described {
                    class: ThrowableClass::TypeError, terminal: Error::UncaughtThrown(ThrowableClass::TypeError),
                    message, trace: None,
                }, Some(($function, $arguments)));
            }
            if matches!(value, Value::Null) {
                let context = diagnostics::Context { source: source.ok_or(Error::InvalidProgram)?, body: trace_body, pc };
                context.null_builtin_argument($function, b"1", $parameter, b"string", output, output_limit)?;
            }
            global_constants.argument_name(value, limits)?
        }};
    }

    macro_rules! dimension_store_result {
        ($label:lifetime, $result:expr) => {
            match $result {
                Err(Error::StringAppend) => route_exception!($label, Raised::Implicit {
                    fault: ImplicitThrowable::StringAppend,
                    terminal: Error::StringAppend,
                    trace: None,
                }, None),
                Err(Error::Data(DataError::IndexOccupied)) => route_exception!($label, Raised::Implicit {
                    fault: ImplicitThrowable::ArrayAppendOccupied,
                    terminal: Error::Data(DataError::IndexOccupied),
                    trace: None,
                }, None),
                result => result?,
            }
        };
    }

    macro_rules! arithmetic_result {
        ($label:lifetime, $result:expr, $op:expr, $a:expr, $b:expr, $invalid_numeric_operand:expr) => {
            match $result {
                Ok(value) => value,
                Err(terminal @ (Error::UnsupportedValue | Error::UnsupportedOperands))
                    if (has_handlers || php_fatal) && $op.arithmetic_symbol().is_some()
                        && ((terminal == Error::UnsupportedValue && (matches!($a, Value::Array(_)) || matches!($b, Value::Array(_))))
                            || $invalid_numeric_operand) =>
                {
                    let symbol = $op.arithmetic_symbol().ok_or(terminal)?;
                    let message = trace::operand_type_message(
                        symbol, $a, $b, &heap, source.map(|s| s.layout), classes, limits.string_bytes,
                    )?;
                    route_exception!($label, Raised::Described {
                        class: ThrowableClass::TypeError,
                        terminal,
                        message, trace: None,
                    }, None);
                }
                Err(error) if has_handlers || php_fatal => {
                    let fault = ArithmeticFault::from_error(error).ok_or(error)?;
                    route_exception!($label, Raised::Implicit { fault: ImplicitThrowable::Arithmetic(fault), terminal: error, trace: None }, None);
                }
                Err(error) => return Err(error),
            }
        };
    }
    // Central check BEFORE any field read/write/bind/offset mutation.
    // The receiver tag and lexical frame are authoritative; data never chooses a scope.
    macro_rules! current_scope {
        ()=>{{if let Some(closure)=active_closure{
                    heap.closure_scope(closure)?.unwrap_or_else(||source.and_then(|s|s.layout.bodies.get(trace_body?)).and_then(|b|b.closure_identity.as_ref()).and_then(|id|id.lexical_class))
                }else{class_authority::scope(source,trace_body)}}};
    }
    macro_rules! field_authority {
        ($label:lifetime,$id:expr,$name:expr) => {{
            let field=class_authority::field(&heap,$id,$name.as_bytes(),source,classes,current_scope!())?;
            if let Some(field)=field {
                let scope=current_scope!();
                if !field.permits(scope,&ancestors) {
                    let context=source.ok_or(Error::InvalidProgram)?;
                    let actual=usize::from(heap.object_class($id)?).checked_sub(1).ok_or(Error::InvalidProgram)?;
                    // An inherited private slot is invisible outside its lexical
                    // owner; dynamic replacement fields are not supported yet.
                    if field.visibility==class_authority::Visibility::Private && actual!=field.owner { return Err(Error::UnsupportedOperands); }
                    let message=class_authority::access_message(context,actual,field.visibility,$name.as_bytes(),false,scope,limits.string_bytes)?;
                    route_exception!($label,Raised::Described {class:ThrowableClass::Error,terminal:Error::UncaughtThrown(ThrowableClass::Error),message,trace:None},None);
                }
            }
            field
        }};
    }
    // Only the VM's implicit __clone frame can reinitialize its own fields.
    // A bit is consumed after a successful store, never on a failed coercion.
    macro_rules! clone_bit {
        ($id:expr,$slot:expr) => {{
            if stack.last().is_some_and(|f|matches!(f.code.get(f.resume.wrapping_sub(1)),Some(Instruction::CloneCall{..})))
                && matches!(slots.get(0),Some(Value::Object(receiver)) if *receiver==$id) {
                1u64 << $slot
            } else {0u64}
        }};
    }
    macro_rules! writable_field {
        ($label:lifetime,$id:expr,$name:expr,$action:expr) => {{
            let field=field_authority!($label,$id,$name);
            if let Some(info)=field.filter(|f|f.readonly){
                let bit=clone_bit!($id,info.slot);
                let initialized=!matches!(heap.property_at($id,$name.as_bytes(), Some(info.slot))?,Some(Value::Undefined));
                let action:&[u8]=$action;
                if (initialized && !stack.last().is_some_and(|f|bit & !f.clone_written != 0)) || action==b"indirectly modify" {
                    let owner=source.and_then(|s|s.layout.classes.get(info.owner)).ok_or(Error::InvalidProgram)?;
                    let message=ByteString::from_slices(&[b"Cannot ",action,b" readonly property ",owner.as_bytes(),b"::$",$name.as_bytes()],limits.string_bytes,limits.string_bytes)?;
                    route_exception!($label,Raised::Described{class:ThrowableClass::Error,terminal:Error::UncaughtThrown(ThrowableClass::Error),message,trace:None},None);
                }
            }
            if let Some(info)=field.filter(|f|f.setter.is_some()){
                let scope=current_scope!();
                if let Some(message)=class_authority::write_error(source.ok_or(Error::InvalidProgram)?,info,scope,&ancestors,$action,$name.as_bytes(),limits.string_bytes)?{
                    route_exception!($label,Raised::Described {class:ThrowableClass::Error,terminal:Error::UncaughtThrown(ThrowableClass::Error),message,trace:None},None);
                }
            }
            field
        }};
    }
    macro_rules! method_authority {
        ($label:lifetime,$function:expr,$member:expr) => {{
            let scope=current_scope!();
            if let Some((owner,visibility))=class_authority::method_access(source,$function,scope,&ancestors)? {
                let context=source.ok_or(Error::InvalidProgram)?;
                let message=class_authority::access_message(context,owner,visibility,$member,true,scope,limits.string_bytes)?;
                route_exception!($label,Raised::Described {class:ThrowableClass::Error,terminal:Error::UncaughtThrown(ThrowableClass::Error),message,trace:None},None);
            }
        }};
    }
    macro_rules! magic_property_active {
        ($stack:expr,$id:expr,$name:expr,$access:expr) => {
            $stack.iter().any(|frame|frame.magic_read.as_ref().is_some_and(|read|
                read.receiver==$id && read.access==$access && read.name.as_bytes()==$name.as_bytes()))
        };
    }
    macro_rules! magic_property_call {
        ($label:lifetime,$read:expr,$dst:expr,$value:expr) => {{
            let read=$read;
            let value=$value;
            let function=read.function;
            let f=functions.get(function).ok_or(Error::InvalidFunction)?;
            let argc=2+usize::from(value.is_some());
            if f.params!=argc || f.ref_mask!=0 {return Err(Error::InvalidProgram);}
            if stack.len()>=MAX_CALL_DEPTH {return Err(Error::CallDepth);}
            let next_total=active_slots.checked_add(f.slots).ok_or(Error::ResourceLimit)?;
            if next_total>MAX_ACTIVE_SLOTS {return Err(Error::ResourceLimit);}
            let mut next=frame_storage.acquire(f.slots)?;
            replace(&mut next,0,Value::Object(read.receiver))?;
            replace(&mut next,1,Value::Bytes(read.name.share()))?;
            if let Some(value)=value{replace(&mut next,2,value)?;}
            crate::memory::reserve(&mut stack,1,MAX_CALL_DEPTH)?;
            let resume=pc.checked_add(1).ok_or(Error::InvalidTarget)?;
            stack.push(SavedFrame{magic_read:Some(read),clone_written:0,request_argc:argc,
                slots,bindings,code:program,resume,dst:$dst,method:active_method,
                finally:active_finally,trace_body,closure:active_closure});
            active_closure=None;
            active_method=true;
            active_finally=function_finally[function];
            trace_body=Some(function);
            slots=next;
            bindings=0;
            program=&f.code;
            active_slots=next_total;
            pc=0;
            continue $label;
        }};
    }
    'dispatch: for _ in 0..limits.steps {
        let instr = program.get(pc).ok_or(Error::MissingReturn)?;
        match instr {
            Instruction::BindGlobal { dst, root } => {
                if element_domain || (active_method && (*dst==0 || stack.is_empty())) || source.is_none(){return Err(Error::InvalidProgram)}
                if heap.live_slots()>=next_gc {
                    collect_at_pressure(&mut heap,&slots,&stack,active_slots,&mut next_gc,&mut gc_remaining,&suspended,active_closure,&[])?;
                }
                // The oldest saved frame is the request root, even in a nested call.
                let (home,count)=match stack.first_mut(){
                    Some(frame)=>(&mut frame.slots,&mut frame.bindings),
                    None=>(&mut slots,&mut bindings),
                };
                let raw=home.get(*root).ok_or(Error::InvalidSlot)?;
                let id=if matches!(raw,Value::Undefined){heap.reference_for(&Value::Null)?}else{heap.reference_for(raw)?};
                replace_binding(&mut heap,home,count,*root,Value::Reference(id),false)?;
                replace_binding(&mut heap,&mut slots,&mut bindings,*dst,Value::Reference(id),false)?;
            },
            Instruction::BindAlias { dst, src } => {
                // A bind to an existing cell does not allocate or trigger collection.
                if heap.live_slots() >= next_gc && !matches!(slots.get(*src), Some(Value::Reference(_))) {
                    collect_at_pressure(&mut heap,&slots,&stack,active_slots,&mut next_gc,&mut gc_remaining,&suspended,active_closure, &[])?;
                }
                let raw=slots.get(*src).ok_or(Error::InvalidSlot)?;
                let payload=heap.dereference(raw)?;
                if !compound_value(payload) && !matches!(payload,Value::Undefined) {return Err(Error::UnsupportedValue);}
                // An existing, validated cell is already bound to the source.
                // Avoid a second dereference and a no-op link transition.
                let id=if let Value::Reference(id)=raw{*id}else{
                    let id=if element_domain {
                        if let Value::Array(table)=raw{heap.reference_flat_vm_table(table)?}else{heap.reference_for(raw)?}
                    }else{heap.reference_for(raw)?};
                    replace_binding(&mut heap,&mut slots,&mut bindings,*src,Value::Reference(id),element_domain)?;
                    id
                };
                replace_binding(&mut heap,&mut slots,&mut bindings,*dst,Value::Reference(id),element_domain)?;
            },
            Instruction::ElementPathAlias { dst,array,parent,key } => {
                if heap.live_slots()>=next_gc {collect_at_pressure(&mut heap,&slots,&stack,active_slots,&mut next_gc,&mut gc_remaining,&suspended,active_closure, &[])?;}
                let p=element_alias::nested::key(read_value!(*parent)?,&mut element_remaining)?;
                let k=element_alias::nested::key(read_value!(*key)?,&mut element_remaining)?;
                let a=element_alias::nested::root(&mut slots,*array)?;
                let id=element_alias::nested::bind(&mut heap,a,&p,k,&mut element_remaining)?;
                replace_binding(&mut heap,&mut slots,&mut bindings,*dst,Value::Reference(id),element_domain)?;
            },
            Instruction::ElementPathBind { array,parent,key,src } => {
                if heap.live_slots()>=next_gc && !matches!(slots.get(*src),Some(Value::Reference(_))){collect_at_pressure(&mut heap,&slots,&stack,active_slots,&mut next_gc,&mut gc_remaining,&suspended,active_closure, &[])?;}
                let p=element_alias::nested::key(read_value!(*parent)?,&mut element_remaining)?;
                let k=element_alias::nested::key(read_value!(*key)?,&mut element_remaining)?;
                let raw=slots.get(*src).ok_or(Error::InvalidSlot)?;
                let payload=heap.dereference(raw)?;
                if !scalar(payload)&&!matches!(payload,Value::Undefined){return Err(Error::UnsupportedValue);}
                let id=heap.reference_for(raw)?;
                let a=element_alias::nested::root(&mut slots,*array)?;
                element_alias::nested::bind_to(&mut heap,a,&p,k,id,&mut element_remaining)?;
                replace_binding(&mut heap,&mut slots,&mut bindings,*src,Value::Reference(id),element_domain)?;
            },
            Instruction::ElementPathGet { dst,array,parent,key,quiet } => {
                let p=element_alias::nested::key(read_value!(*parent)?,&mut element_remaining)?;
                let k=element_alias::nested::key(read_value!(*key)?,&mut element_remaining)?;
                let Value::Array(a)=slots.get(*array).ok_or(Error::InvalidSlot)? else{return Err(Error::InvalidProgram);};
                let v=element_alias::nested::get(&heap,a,&p,&k,*quiet,&mut element_remaining)?;
                write(&mut heap,&mut slots,*dst,v)?;
            },
            Instruction::ElementAlias { dst, array, key } => {
                if heap.live_slots() >= next_gc {
                    collect_at_pressure(&mut heap,&slots,&stack,active_slots,&mut next_gc,&mut gc_remaining,&suspended,active_closure, &[])?;
                }
                let k=array_key(read_value!(*key)?)?;
                let id=element_alias::with_table(&mut heap,&mut slots,*array,|h,a|element_alias::bind(h,a,k,&mut element_remaining))?;
                replace_binding(&mut heap,&mut slots,&mut bindings,*dst,Value::Reference(id),element_domain)?;
            },
            Instruction::ElementBind { array,key,src } => {
                if heap.live_slots()>=next_gc && !matches!(slots.get(*src),Some(Value::Reference(_))){
                    collect_at_pressure(&mut heap,&slots,&stack,active_slots,&mut next_gc,&mut gc_remaining,&suspended,active_closure, &[])?;
                }
                let k=array_key(read_value!(*key)?)?;
                let raw=slots.get(*src).ok_or(Error::InvalidSlot)?;
                let payload=heap.dereference(raw)?;
                if !scalar(payload)&&!matches!(payload,Value::Undefined){return Err(Error::UnsupportedValue);}
                let id=heap.reference_for(raw)?;
                element_alias::with_table(&mut heap,&mut slots,*array,|h,a|element_alias::bind_to(h,a,k,id,&mut element_remaining))?;
                replace_binding(&mut heap,&mut slots,&mut bindings,*src,Value::Reference(id),element_domain)?;
            },
            Instruction::PropertyAlias { dst, object, name } => {
                if heap.live_slots() >= next_gc {
                    collect_at_pressure(&mut heap,&slots,&stack,active_slots,&mut next_gc,&mut gc_remaining,&suspended,active_closure, &[])?;
                }
                let Value::Object(id)=read_value!(*object)? else {return Err(Error::UnsupportedOperands);};
                let id=*id;
                let meta=writable_field!('dispatch,id,name,b"indirectly modify");
                if let Some(field)=meta.filter(|f|f.contract.is_some()){
                    if field.contract.is_some_and(|c|!c.nullable)&&matches!(heap.property_at(id,name.as_bytes(),Some(field.slot))?,Some(Value::Undefined)){
                        let owner=source.and_then(|s|s.layout.classes.get(field.owner)).ok_or(Error::InvalidProgram)?;
                        let message=ByteString::from_slices(&[b"Cannot access uninitialized non-nullable property ",owner.as_bytes(),b"::$",name.as_bytes(),b" by reference"],limits.string_bytes,limits.string_bytes)?;
                        route_exception!('dispatch,Raised::Described{class:ThrowableClass::Error,terminal:Error::UncaughtThrown(ThrowableClass::Error),message,trace:None},None);
                    }
                    return Err(Error::UnsupportedOperands)
                }
                let reference=heap.reference_property_at(id,name,meta.map(|f|f.slot))?;
                replace_binding(&mut heap,&mut slots,&mut bindings,*dst,Value::Reference(reference),element_domain)?;
            },
            Instruction::PropertyBind { object, name, src } => {
                let Value::Object(id)=read_value!(*object)? else {return Err(Error::UnsupportedOperands);};
                let id=*id;
                let Some(Value::Reference(reference))=slots.get(*src) else {return Err(Error::ReferenceArgument);};
                let meta=writable_field!('dispatch,id,name,b"indirectly modify");
                if meta.is_some_and(|f|f.contract.is_some()) { return Err(Error::UnsupportedOperands); }
                heap.bind_property_at(id,name,*reference,meta.map(|f|f.slot))?;
            },
            Instruction::PropertyUnset { object, name } => {
                let Value::Object(id)=read_value!(*object)? else {return Err(Error::UnsupportedOperands);};
                let id=*id;
                if source.is_some() && !element_domain && !classes.is_empty() {
                    let scope=current_scope!();
                    let field=class_authority::field(&heap,id,name.as_bytes(),source,classes,scope)?;
                    if (field.is_some_and(|f|!f.permits(scope,&ancestors)) || heap.property_at(id,name.as_bytes(),field.map(|f|f.slot))?.is_none())
                        && !magic_property_active!(&stack,id,name,MagicAccess::Unset)
                    {
                        if let Some(function)=classes::property_hook(&heap,id,classes,b"__unset")?{
                            let read=MagicRead{receiver:id,name:name.share(),access:MagicAccess::Unset,field:None,function};
                            magic_property_call!('dispatch,read,*object,None::<Value>);
                        }
                    }
                }
                let field = writable_field!('dispatch,id,name,b"unset");
                // The strict embedding API only admits typed slot removal.
                let declared = php_fatal || field.is_some_and(|f| f.contract.is_some());
                if !declared || heap.object_class(id)? == 0 {
                    heap.unset_property(id, name.as_bytes())?;
                } else if heap.property_at(id, name.as_bytes(),field.map(|f|f.slot))?.is_some() {
                    // Class property slots keep their position for field metadata.
                    heap.unset_declared(id, name.as_bytes(),field.map(|f|f.slot))?;
                }
            },
            Instruction::CloneObject{dst,src,temporary}=>{
                method_allocations=true;
                if reclaim_objects || heap.live_slots()>=next_gc || matches!(program.get(pc.wrapping_sub(1)),Some(Instruction::Clear{..})) {
                    reclaim_objects=false;
                    collect_at_pressure(&mut heap,&slots,&stack,active_slots,&mut next_gc,&mut gc_remaining,&suspended,active_closure,&[])?;
                }
                let Value::Object(id)=read_value!(*src)? else {
                    let message=ByteString::from_slices(&[b"__clone method called on non-object"],limits.string_bytes,limits.string_bytes)?;
                    route_exception!('dispatch,Raised::Described{class:ThrowableClass::Error,terminal:Error::UncaughtThrown(ThrowableClass::Error),message,trace:None},None);
                };
                let tag=heap.object_class(*id)?;
                if tag>0 && tag<=64 && source.is_some_and(|s|s.layout.generator(tag).is_some() || s.layout.enum_mask&(1u64<<(tag-1))!=0){
                    if !php_fatal && !has_handlers{return Err(Error::UnsupportedOperands);}
                    let name=trace::object_name(&heap,*id,source.map(|s|s.layout),classes)?;
                    let message=ByteString::from_slices(&[b"Trying to clone an uncloneable object of class ",name],limits.string_bytes,limits.string_bytes)?;
                    route_exception!('dispatch,Raised::Described{class:ThrowableClass::Error,terminal:Error::UncaughtThrown(ThrowableClass::Error),message,trace:None},None);
                }
                let copy=heap.shallow_clone(*id)?;
                write(&mut heap,&mut slots,*dst,Value::Object(copy))?;
                if *temporary {
                    replace(&mut slots,*src,Value::Undefined)?;
                    // Preserve the release order of nested temporaries. The
                    // new object and all caller aliases are already roots.
                    collect_at_pressure(&mut heap,&slots,&stack,active_slots,&mut next_gc,&mut gc_remaining,&suspended,active_closure,&[])?;
                }
            },
            Instruction::ObjectNew { dst } => {
                // No unrooted instruction intermediate is live at this point.
                if heap.live_slots() >= next_gc {
                    collect_at_pressure(&mut heap,&slots,&stack,active_slots,&mut next_gc,&mut gc_remaining,&suspended,active_closure, &[])?;
                }
                let id=heap.object()?;
                write(&mut heap,&mut slots,*dst,Value::Object(id))?;
            },
            Instruction::ThrowableNew {dst,..}|Instruction::ErrorExceptionNew{dst,..}=>{
                let (class,[message,code,severity,filename,line,previous])=match instr{
                    Instruction::ThrowableNew{class,args:[m,c,p],..}=>(*class,[*m,*c,None,None,None,*p]),
                    Instruction::ErrorExceptionNew{args,..}=>(ThrowableClass::ErrorException,*args),
                    _=>return Err(Error::InvalidProgram)
                };
                let message = if let Some(slot) = message {
                    let value = read_value!(slot)?;
                    if matches!(value,Value::Object(_)|Value::Array(_)) && (has_handlers||php_fatal){
                        let ty=if let Value::Object(id)=value{trace::object_name(&heap,*id,source.map(|s|s.layout),classes)?}else{b"array".as_slice()};
                        let (owner,call):(&[u8],&[u8])=if class==ThrowableClass::ErrorException{(b"ErrorException",b"ErrorException->__construct")}else if CatchTypes::for_class(b"Error").matches(class){(b"Error",b"Error->__construct")}else{(b"Exception",b"Exception->__construct")};
                        let message=ByteString::from_slices(&[owner,b"::__construct(): Argument #1 ($message) must be of type string, ",ty,b" given"],limits.string_bytes,limits.string_bytes)?;
                        route_exception!('dispatch,Raised::Described{class:ThrowableClass::TypeError,terminal:Error::UncaughtThrown(ThrowableClass::TypeError),message,trace:None},Some((call,&[value])));
                    }
                    if matches!(value, Value::Null) { return Err(Error::UnsupportedOperands); }
                    let Value::Bytes(bytes) = scalar_cast::apply(CastKind::String, value, limits.string_bytes, &mut cast_remaining)?
                    else { return Err(Error::InvalidProgram); };
                    Some(bytes)
                } else { None };
                let code = if let Some(slot) = code {
                    let value = read_value!(slot)?;
                    string_operation_work::unary(value, &mut string_operation_remaining)?;
                    integer_coercion::parameter(value, limits.string_bytes)?
                } else { 0 };
                let previous = if let Some(slot) = previous {
                    match read_value!(slot)? {
                        Value::Null => None,
                        Value::Object(id) if heap.throwable(*id)?.is_some() => Some(*id),
                        _ => return Err(Error::UnsupportedOperands),
                    }
                } else { None };
                // The previous exception is still rooted in its argument slot.
                if heap.live_slots() >= next_gc {
                    collect_at_pressure(&mut heap, &slots, &stack, active_slots, &mut next_gc, &mut gc_remaining, &suspended, active_closure, &[])?;
                }
                let severity=if let Some(s)=severity{integer_coercion::parameter(read_value!(s)?,limits.string_bytes)?}else{1};
                let filename=if let Some(s)=filename{match read_value!(s)?{
                    Value::Null=>None,Value::Bytes(b)=>Some(b.share()),_=>return Err(Error::UnsupportedOperands)
                }}else{None};
                let line=if let Some(s)=line{match read_value!(s)?{
                    Value::Null=>None,v=>Some(u32::try_from(integer_coercion::parameter(v,limits.string_bytes)?).map_err(|_|Error::UnsupportedOperands)?)
                }}else{None};
                let object = heap.new_throwable(class, message, code, previous)?;
                if let Some(source) = source {
                    let mut location = trace::capture(source, trace::Active { body: trace_body, pc, slots: &slots },
                                                   &stack, &heap, None, &mut trace_remaining)?;
                    if class==ThrowableClass::FiberError {
                        if let Some(caller)=stack.last(){
                            location.line=trace::site(source.layout,caller.trace_body,caller.resume.saturating_sub(1)).map_or(location.line,|s|s.line);
                        }
                    }
                    location.severity=severity;
                    if let Some(line)=line {location.line=line;}else if filename.is_some(){location.line=0;}
                    location.filename=filename;
                    heap.set_throwable_trace(object, location)?;
                }
                write(&mut heap, &mut slots, *dst, Value::Object(object))?;
            },
            Instruction::Throw { src } => {
                let raised = Raised::from_operand(read_value!(*src)?, &heap)?;
                route_exception!('dispatch, raised, None);
            },
            Instruction::BindClosure{dst,closure,object,scope,invoke}=>{
                let ctx=source.ok_or(Error::InvalidProgram)?;
                let Value::Object(id)=read_value!(*closure)?.share() else{return Err(Error::UnsupportedOperands)};
                let function=heap.closure_function(id)?.ok_or(Error::UnsupportedOperands)?;
                let meta=ctx.layout.bodies.get(function).and_then(|b|b.closure_identity.as_ref()).ok_or(Error::InvalidProgram)?;
                let new=match read_value!(*object)?{
                    Value::Object(id)=>Some(*id),Value::Null if !*invoke=>None,_=>return Err(Error::UnsupportedOperands)
                };
                let mut warning:Option<&[u8]>=None;
                let unknown;
                let mut scope_id=heap.closure_scope(id)?.unwrap_or(meta.lexical_class);
                let value=if *invoke{Some(read_value!(*object)?)}else if let Some(s)=scope{Some(read_value!(*s)?)}else{None};
                match value{
                    Some(Value::Object(o))=>{
                        scope_id=usize::from(heap.object_class(*o)?).checked_sub(1).filter(|n|*n<ctx.layout.classes.len());
                        if scope_id.is_none(){warning=Some(b"Cannot bind closure to scope of internal class stdClass")}
                    },
                    Some(Value::Null)=>scope_id=None,
                    Some(Value::Bytes(name)) if name.as_bytes()!=b"static"=>{
                        scope_id=ctx.layout.classes.iter().position(|c|c.as_bytes().eq_ignore_ascii_case(name.as_bytes()));
                        if scope_id.is_none(){
                            unknown=ByteString::from_slices(&[b"Class \"",
                                name.as_bytes(),b"\" not found"],limits.string_bytes,limits.string_bytes)?;
                            warning=Some(unknown.as_bytes());
                        }
                    },
                    None|Some(Value::Bytes(_))=>{},
                    _=>return Err(Error::UnsupportedOperands)
                }
                if meta.is_static && new.is_some(){warning=Some(b"Cannot bind an instance to a static closure");}
                if new.is_none() && meta.uses_this && meta.receiver.is_some() && heap.closure_captures(id)?.is_some_and(|c|c.iter().any(|(s,v)| Some(*s)==meta.receiver && matches!(v,Value::Object(_)))){warning=Some(b"Cannot unbind $this of closure using $this");}
                if let Some(msg)=warning{
                    if let Some(src)=warning_source.filter(|_|show_warnings){diagnostics::Context{source:src,body:trace_body,pc}.warning(output,output_limit,&[msg])?;}
                    write(&mut heap,&mut slots,*dst,Value::Null)?;
                }else{
                    if heap.live_slots()>=next_gc {collect_at_pressure(&mut heap,&slots,&stack,active_slots,&mut next_gc,&mut gc_remaining,&suspended,active_closure,&[])?;}
                    let captures=heap.closure_captures(id)?.ok_or(Error::InvalidProgram)?;
                    let mut values=Vec::new();
                    crate::memory::reserve(&mut values,captures.len(),MAX_ARGS)?;
                    for (slot,v) in captures{if Some(*slot)!=meta.receiver{values.push((*slot,v.share()));}}
                    if let (Some(slot),Some(o))=(meta.receiver,new){crate::memory::reserve(&mut values,1,MAX_ARGS)?;values.push((slot,Value::Object(o)));}
                    let rebound=heap.rebind_closure(function,values,scope_id)?;
                    write(&mut heap,&mut slots,*dst,Value::Object(rebound))?;
                }
            }
            Instruction::MissingMethod{receiver,name}=>{
                let target=read_value!(*receiver)?;
                let message=if let Value::Object(id)=target{
                    let owner=trace::object_name(&heap,*id,source.map(|s|s.layout),classes)?;
                    ByteString::from_slices(&[b"Call to undefined method ",owner,b"::",name.as_bytes(),b"()"],limits.string_bytes,limits.string_bytes)?
                }else{
                    let kind=diagnostics::Context::receiver_name(target)?;
                    ByteString::from_slices(&[b"Call to a member function ",name.as_bytes(),b"() on ",kind],limits.string_bytes,limits.string_bytes)?
                };
                route_exception!('dispatch,Raised::Described{class:ThrowableClass::Error,terminal:Error::UncaughtThrown(ThrowableClass::Error),message,trace:None},None);
            },
            Instruction::StaticConstructorFault { message } => {
                let terminal = Error::UncaughtThrown(ThrowableClass::Error);
                let raised = match message {
                    Some(message) => Raised::Described {
                        class: ThrowableClass::Error, terminal, message: message.share(), trace: None,
                    },
                    None => Raised::Implicit {
                        fault: ImplicitThrowable::CannotCallConstructor, terminal, trace: None,
                    },
                };
                route_exception!('dispatch, raised, None);
            },
            Instruction::ResolveStaticMethodName { target, name, names } => {
                use static_method_name::Resolution;
                let resolution = names.resolve(read_value!(*name)?, &heap, limits)?;
                let terminal = Error::UncaughtThrown(ThrowableClass::Error);
                match resolution {
                    Resolution::Direct(index) => write(&mut heap, &mut slots, *target, Value::Int(index as i64))?,
                    Resolution::Magic(truncated) => {
                        if let Some(bytes) = truncated {
                            write(&mut heap, &mut slots, *name, Value::Bytes(bytes))?;
                        }
                        write(&mut heap, &mut slots, *target, Value::Int(0))?;
                    },
                    Resolution::NotString => {
                        route_exception!('dispatch, Raised::Implicit {
                            fault: ImplicitThrowable::MethodNameNotString, terminal, trace: None,
                        }, None);
                    },
                    Resolution::Fault(message) => {
                        route_exception!('dispatch, Raised::Described {
                            class: ThrowableClass::Error, terminal, message, trace: None,
                        }, None);
                    },
                }
            },
            Instruction::StaticCallArityFault => return Err(Error::ArgumentCount),
            Instruction::StaticMethodAccess { function } => {
                let context=source.ok_or(Error::InvalidProgram)?;
                let body=context.layout.bodies.get(*function).ok_or(Error::InvalidProgram)?;
                method_authority!('dispatch,*function,body.name.as_bytes());
            },
            Instruction::ClassNew {dst,class}=>{
                let c=classes.get(*class).ok_or(Error::InvalidProgram)?;
                if let Some(context)=source {
                    if let Some(info)=context.layout.authority.types.get(*class) {
                        use class_authority::Kind;
                        let scope=current_scope!();
                        let name=context.layout.classes.get(*class).ok_or(Error::InvalidProgram)?.as_bytes();
                        let message=match info.kind {
                            Kind::Interface|Kind::Abstract=>Some(ByteString::from_slices(&[if info.kind==Kind::Interface {b"Cannot instantiate interface ".as_slice()}else{b"Cannot instantiate abstract class "},name],limits.string_bytes,limits.string_bytes)?),
                            _=>if let Some((owner,vis))=info.constructor.filter(|(_,vis)|*vis!=class_authority::Visibility::Public) {
                                let function=classes::constructor_function(&heap,owner,classes)?;
                                if class_authority::method_access(source,function,scope,&ancestors)?.is_some() {
                                    Some(class_authority::access_message(context,owner,vis,b"__construct",true,scope,limits.string_bytes)?)
                                }else{None}
                            }else{None},
                        };
                        if let Some(message)=message {
                            route_exception!('dispatch,Raised::Described {class:ThrowableClass::Error,terminal:Error::UncaughtThrown(ThrowableClass::Error),message,trace:None},None);
                        }
                    }
                }
                heap.charge_class_work(class_costs[*class])?;
                method_allocations |= active_method && source.is_some();
                // A dropped method result or iterator may still be reachable through aliases,
                // other frames or arrays. Reclaim only after a full root trace.
                if reclaim_objects || heap.live_slots()>=next_gc {
                    collect_at_pressure(&mut heap,&slots,&stack,active_slots,&mut next_gc,&mut gc_remaining,&suspended,active_closure, &[])?;
                    reclaim_objects=false;
                }
                let tag=classes::tag(*class)?;
                let id=if source.and_then(|s|s.layout.authority.types.get(*class)).is_some_and(|t|!t.fields.is_empty()) {
                    heap.class_object_with_metadata(tag, &c.properties, true, mode == ArrayMode::Segmented)?
                } else { heap.class_object(tag,&c.properties)? };
                write(&mut heap,&mut slots,*dst,Value::Object(id))?;
            },
            Instruction::InstanceOf { dst, src, target } => {
                let result = match read_value!(*src)? {
                    Value::Object(id) => {
                        let tag = heap.object_class(*id)?;
                        match target {
                            InstanceType::User(class) => accepts_receiver(*class, tag),
                            InstanceType::StdClass => tag == 0,
                            InstanceType::Throwable(types) =>
                                ThrowableClass::from_tag(tag).is_some_and(|class| types.matches(class)),
                            InstanceType::Generator=>source.is_some_and(|s|s.layout.generator(tag).is_some()),
                            InstanceType::Absent => false,
                        }
                    },
                    _ => false,
                };
                write(&mut heap, &mut slots, *dst, Value::Bool(result))?;
            },
            Instruction::TypeInspect { dst, src, op } => {
                let value = read_value!(*src)?;
                let result = match (*op, value) {
                    (TypeOperation::ClassExists | TypeOperation::InterfaceExists | TypeOperation::FunctionExists, Value::Bytes(name)) => {
                        Value::Bool(type_inspection::declaration_exists(*op, name.as_bytes(), classes, source)?)
                    },
                    (TypeOperation::ClassExists | TypeOperation::InterfaceExists | TypeOperation::FunctionExists, _) => {
                        // Weak scalar conversions yield only numeric names or
                        // the empty string, neither a PHP declaration name.
                        if !source.is_some_and(|s|s.layout.strict_types) && matches!(read_value!(*src)?,Value::Int(_)|Value::Float(_)|Value::Bool(_)) {
                            Value::Bool(false)
                        }else{return Err(Error::UnsupportedOperands);}

                    },
                    (TypeOperation::ClassMethods,value)=>{
                        let ctx=source.ok_or(Error::InvalidProgram)?;
                        let n=match value{
                            Value::Bytes(name)=>{
                                let name=name.as_bytes().strip_prefix(b"\\").unwrap_or(name.as_bytes());
                                classes.iter().position(|c|c.name.as_bytes().eq_ignore_ascii_case(name)).ok_or(Error::UnsupportedOperands)?
                            }
                            Value::Object(id)=>heap.object_class(*id)?.checked_sub(1).ok_or(Error::UnsupportedOperands)? as usize,
                            _=>return Err(Error::UnsupportedOperands)
                        };
                        let types=&ctx.layout.authority.types;
                        let info=types.get(n).ok_or(Error::UnsupportedOperands)?;
                        let mask=if info.kind==class_authority::Kind::Interface{(1u64<<n)|info.interfaces}else{ancestors[n]};
                        let mut out=empty_array(mode);
                        let scope=current_scope!();
                        // Descendants precede inherited declarations. Preserve source order within each owner.
                        for owner in (0..=n).rev().filter(|i|mask&(1u64<<i)!=0){
                            for (name,visibility) in &types[owner].declared{
                                if !visibility.permits(owner,scope,&ancestors){continue;}
                                heap.charge_class_work((1+name.len())*(1+out.len()))?;
                                if (0..out.len()).any(|i|matches!(out.entry(i),Some((_,Value::Bytes(s))) if s.as_bytes().eq_ignore_ascii_case(name.as_bytes()))){continue;}
                                out.append(Value::Bytes(ByteString::from_bytes(name.as_bytes(),limits.string_bytes)?)).map_err(|(e,_)|e)?;
                            }
                        }
                        Value::Array(out)
                    }
                    (TypeOperation::ClassVars,Value::Bytes(name))=>{
                        let ctx=source.ok_or(Error::InvalidProgram)?;
                        let n=classes.iter().position(|c|c.name.as_bytes().eq_ignore_ascii_case(name.as_bytes())).ok_or(Error::UnsupportedOperands)?;
                        let mut out=empty_array(mode);
                        let scope=current_scope!();
                        for (index,(name,value)) in classes[n].properties.iter().enumerate(){
                            if matches!(value,Value::Undefined){continue}
                            heap.charge_class_work(name.len()+1)?;
                            if ctx.layout.authority.types.get(n).and_then(|t|t.fields.get(index)).is_some_and(|f|!f.permits(scope,&ancestors)){continue}
                            out.set(ArrayKey::bytes(name.as_bytes()),value.share()).map_err(|(e,_)|e)?;
                        }
                        Value::Array(out)
                    }
                    (TypeOperation::Keys|TypeOperation::Values,Value::Array(a))=>{
                        let mut out=empty_array(mode);
                        for i in 0..a.len(){
                            let (k,v)=a.entry(i).ok_or(Error::InvalidProgram)?;
                            heap.charge_class_work(1+k.as_bytes().map_or(0,|s|s.len()))?;
                            let item=if *op==TypeOperation::Values{v.share()}
                            else if let Some(n)=k.as_int(){Value::Int(n)}
                            else{Value::Bytes(ByteString::from_bytes(k.as_bytes().ok_or(Error::InvalidProgram)?,limits.string_bytes)?)};
                            out.append(item).map_err(|(e,_)|e)?;
                        }
                        Value::Array(out)
                    }
                    (TypeOperation::ClassOf,Value::Object(id))=>Value::Bytes(ByteString::from_bytes(trace::object_name(&heap,*id,source.map(|s|s.layout),classes)?,limits.string_bytes)?),
                    (TypeOperation::ClassOf,other)=>{
                        let ty=if matches!(other,Value::Bool(_)){b"bool".as_slice()}else{diagnostics::Context::receiver_name(other)?};
                        let message=ByteString::from_slices(&[br#"Cannot use "::class" on "#,ty],limits.string_bytes,limits.string_bytes)?;
                        let class=ThrowableClass::TypeError;
                        route_exception!('dispatch,Raised::Described{class,terminal:Error::UncaughtThrown(class),message,trace:None},None);
                    }
                    (TypeOperation::FirstValue | TypeOperation::CurrentKey | TypeOperation::FirstKey | TypeOperation::LastKey, Value::Array(a))=>{
                        let index=match op{
                            TypeOperation::LastKey=>a.len().saturating_sub(1),
                            TypeOperation::FirstKey=>0,
                            _=>a.cursor(),
                        };
                        match a.entry(index){
                            None if *op==TypeOperation::FirstValue=>Value::Bool(false),
                            None=>Value::Null,
                            Some((_,v)) if *op==TypeOperation::FirstValue=>heap.dereference(v)?.share(),
                            Some((k,_))=>if let Some(n)=k.as_int(){Value::Int(n)}else{Value::Bytes(ByteString::from_bytes(k.as_bytes().ok_or(Error::InvalidProgram)?,limits.string_bytes)?)}
                        }
                    }
                    (TypeOperation::FirstValue | TypeOperation::CurrentKey | TypeOperation::FirstKey | TypeOperation::LastKey, _)=>return Err(Error::UnsupportedOperands),
                    (TypeOperation::MethodExists, value) => {
                        Value::Bool(type_inspection::method_exists(value, &heap, classes, source, &ancestors)?)
                    },
                    (TypeOperation::ArrayKeyExists | TypeOperation::PropertyExists | TypeOperation::StrContains
                        | TypeOperation::StrStartsWith | TypeOperation::StrEndsWith, value) => {
                        Value::Bool(type_inspection::paired_predicate(*op, value, &heap, classes, &mut string_operation_remaining)?)
                    },
                    (TypeOperation::IsCallable, value) => {
                        let linked = source.ok_or(Error::InvalidProgram)?;
                        let context = return_types::Context {
                            heap: &heap, source: linked, classes, ancestors: &ancestors,
                            body: trace_body.unwrap_or(usize::MAX), pc,
                        };
                        Value::Bool(context.callable(value, &mut cast_remaining)?)
                    },
                    (TypeOperation::GetDebugType, Value::Object(id)) => {
                        if heap.closure_function(*id)?.is_some() {
                            Value::Bytes(ByteString::from_bytes(b"Closure", limits.string_bytes)?)
                        } else {
                            let tag = heap.object_class(*id)?;
                            Value::Bytes(classes::display_name(tag, classes, source, limits.string_bytes, &mut builtin_names)?)
                        }
                    },
                    (TypeOperation::Chr, Value::Bytes(_) | Value::Float(_)) if source.is_some() => {
                        let context = return_types::Context {
                            heap: &heap, source: source.ok_or(Error::InvalidProgram)?, classes,
                            ancestors: &ancestors, body: trace_body.unwrap_or(usize::MAX), pc,
                        };
                        let choices = return_types::ScalarCoercion {
                            int: true, float: false, string: false, boolean: false,
                        };
                        let number = return_types::coerce(value, choices, &context, limits.string_bytes,
                            &mut cast_remaining, &mut trace_remaining, output, output_limit)?
                            .ok_or(Error::UnsupportedOperands)?;
                        type_inspection::evaluate(*op, &number, limits.string_bytes,
                            &mut string_operation_remaining, &mut cast_remaining)?
                    }
                    _ => type_inspection::evaluate(*op, value, limits.string_bytes,
                        &mut string_operation_remaining, &mut cast_remaining)?,
                };
                write(&mut heap, &mut slots, *dst, result)?;
            },
            Instruction::GetClass { dst, src } => {
                let value = read_value!(*src)?;
                let Value::Object(id) = value else {
                    route_exception!('dispatch, Raised::Implicit {
                        fault: ImplicitThrowable::GetClassArgument(exceptions::NonObjectType::of(value)?),
                        terminal: Error::UncaughtThrown(ThrowableClass::TypeError),
                        trace: None,
                    // PHP lowers get_class directly and records the caller's
                    // location without adding a synthetic builtin frame.
                    }, None);
                };
                let name = if heap.closure_function(*id)?.is_some() {
                    ByteString::from_bytes(b"Closure", limits.string_bytes)?
                } else {
                    let tag = heap.object_class(*id)?;
                    classes::display_name(tag, classes, source, limits.string_bytes, &mut builtin_names)?
                };
                write(&mut heap, &mut slots, *dst, Value::Bytes(name))?;
            },
            Instruction::PropertyGet { dst, object, .. } | Instruction::QuietPropertyGet { dst, object, .. }
            | Instruction::ComputedRead{dst,object,..} => {
                let quiet=match instr {
                    Instruction::QuietPropertyGet{mode,..}=>Some(*mode),
                    Instruction::ComputedRead{quiet,..}=>*quiet,
                    _=>None,
                };
                // Return from __isset into the original instruction. Only a
                // positive check may enter __get, using the same object/name.
                let mut checked=None;
                if let Some((read,result))=magic_result.take() {
                    if read.access==MagicAccess::Isset {
                        let present=truth(heap.dereference(&result)?)?;
                        if !present || quiet==Some(QuietPropertyMode::Isset) {
                            let value=if present { Value::Bool(true) } else { Value::Null };
                            write(&mut heap,&mut slots,*dst,value)?;
                            pc=pc.checked_add(1).ok_or(Error::InvalidTarget)?;
                            continue;
                        }
                        checked=Some(read);
                    }else{
                    let result=if let Some((field,contract))=read.field.and_then(|f|f.contract.map(|c|(f,c))) {
                        let ctx=source.ok_or(Error::InvalidProgram)?;
                        let context=return_types::Context {heap:&heap,source:ctx,classes,ancestors:&ancestors,body:trace_body.unwrap_or(usize::MAX),pc};
                        let Some(value)=contract.verify(&result,&context,limits.string_bytes,&mut cast_remaining,&mut trace_remaining,output,output_limit)? else {
                            let actual=match &result {
                                Value::Null=>b"null".as_slice(), Value::Bool(_)=>b"bool", Value::Int(_)=>b"int",
                                Value::Float(_)=>b"float", Value::Bytes(_)=>b"string", Value::Array(_)=>b"array",
                                Value::Object(id)=>trace::object_name(&heap,*id,Some(ctx.layout),classes)?,
                                _=>return Err(Error::InvalidProgram),
                            };
                            let owner=ctx.layout.classes.get(field.owner).ok_or(Error::InvalidProgram)?.as_bytes();
                            let getter_owner=ctx.layout.bodies.get(read.function).and_then(|b|b.class)
                                .and_then(|i|ctx.layout.classes.get(i)).ok_or(Error::InvalidProgram)?.as_bytes();
                            let message=ByteString::from_slices(&[
                                b"Value of type ",actual,b" returned from ",getter_owner,
                                b"::__get() must be compatible with unset property ",owner,b"::$",
                                read.name.as_bytes(),b" of type ",contract.name(),
                            ],limits.string_bytes,limits.string_bytes)?;
                            let class=ThrowableClass::TypeError;
                            route_exception!('dispatch,Raised::Described{class,terminal:Error::UncaughtThrown(class),message,trace:None},None);
                        };
                        value
                    }else{result};
                    write(&mut heap,&mut slots,*dst,result)?;
                    pc=pc.checked_add(1).ok_or(Error::InvalidTarget)?;
                    continue;
                    }
                }
                let computed;
                let name=if let Some(read)=checked.as_ref(){&read.name}else{match instr{
                    Instruction::PropertyGet{name,..}|Instruction::QuietPropertyGet{name,..}=>name,
                    Instruction::ComputedRead{key,..}=>{
                        let Value::Bytes(bytes)=scalar_cast::apply(CastKind::String,read_value!(*key)?,limits.string_bytes,&mut cast_remaining)? else{return Err(Error::InvalidProgram)};
                        computed=bytes;
                        &computed
                    }
                    _=>return Err(Error::InvalidProgram)
                }};
                let saved_receiver;
                let receiver=if let Some(read)=checked.as_ref(){
                    saved_receiver=Value::Object(read.receiver);
                    &saved_receiver
                }else if quiet.is_some(){read_raw(&heap,&slots,*object)?}
                else{read_value!(*object)?};
                let v = match receiver {
                    Value::Object(id) => {
                        let id=*id;
                        let scope=current_scope!();
                        let resolved=class_authority::field(&heap,id,name.as_bytes(),source,classes,scope)?;
                        // In PHP mode an ancestor's private property is absent
                        // outside that scope unless the subclass redeclares it.
                        let hidden=if let Some(field)=resolved.filter(|f|php_fatal && f.visibility==class_authority::Visibility::Private && Some(f.owner)!=scope) {
                            usize::from(heap.object_class(id)?) != field.owner + 1
                        } else {false};
                        let inaccessible=!hidden && resolved.is_some_and(|f|!f.permits(scope,&ancestors));
                        let value=if hidden {None} else {heap.property_at(id,name.as_bytes(),resolved.map(|f|f.slot))?};
                        let was_unset=matches!(value,Some(Value::Undefined)) && heap.explicitly_unset(id,name.as_bytes(),resolved.map(|f|f.slot))?;
                        if source.is_some() && !element_domain && (checked.is_some() || inaccessible || value.is_none() || was_unset) {
                            let typed_field=checked.as_ref().and_then(|c|c.field)
                                .or_else(||if was_unset && !inaccessible {resolved}else{None});
                            let already_running=|access|magic_property_active!(&stack,id,name,access);
                            let probe=if quiet.is_some() && checked.is_none() {
                                classes::property_hook(&heap,id,classes,b"__isset")?
                            }else{None};
                            let hook=if let Some(function)=probe {
                                (!already_running(MagicAccess::Isset)).then_some((function,true))
                            }else if quiet.is_none() || quiet==Some(QuietPropertyMode::Value) || checked.is_some() {
                                if already_running(MagicAccess::Get){None}
                                else{classes::property_hook(&heap,id,classes,b"__get")?.map(|function|(function,false))}
                            }else{None};
                            if let Some((function,checking))=hook {
                                let access=if checking{MagicAccess::Isset}else{MagicAccess::Get};
                                let read=MagicRead{receiver:id,name:name.share(),access,field:typed_field,function};
                                magic_property_call!('dispatch,read,*dst,None::<Value>);
                            }
                        }
                        if quiet.is_some() {
                            let v=if inaccessible || checked.is_some(){Value::Null}
                                else{value.filter(|v|!matches!(v,Value::Undefined)).map(Value::share).unwrap_or(Value::Null)};
                            if active_method&&source.is_none()&&!scalar(&v){return Err(Error::UnsupportedValue);}
                            write(&mut heap,&mut slots,*dst,v)?;
                            pc=pc.checked_add(1).ok_or(Error::InvalidTarget)?;
                            continue;
                        }
                        let field=if inaccessible {field_authority!('dispatch,id,name)}else{resolved};
                        match value {
                        Some(Value::Undefined) => {
                            let field=field.filter(|f|f.contract.is_some()).ok_or(Error::InvalidProgram)?;
                            let context=source.ok_or(Error::InvalidProgram)?;
                            let owner=context.layout.classes.get(field.owner).ok_or(Error::InvalidProgram)?.as_bytes();
                            let message=ByteString::from_slices(&[b"Typed property ",owner,b"::$",name.as_bytes(),b" must not be accessed before initialization"],limits.string_bytes,limits.string_bytes)?;
                            route_exception!('dispatch,Raised::Described {class:ThrowableClass::Error,terminal:Error::UncaughtThrown(ThrowableClass::Error),message,trace:None},None);
                        },
                        Some(value) => value.share(),
                        None => {
                            let context = warning_source.ok_or(Error::MissingProperty)?;
                            let tag = heap.object_class(id)?;
                            // Built-in Throwables have a different visibility
                            // contract. Do not pretend their fields are absent.
                            if ThrowableClass::from_tag(tag).is_some() { return Err(Error::MissingProperty); }
                            if show_warnings {
                                let class = if tag == 0 { b"stdClass".as_slice() } else {
                                    context.layout.classes.get(usize::from(tag - 1))
                                        .ok_or(Error::InvalidProgram)?.as_bytes()
                                };
                                diagnostics::Context { source: context, body: trace_body, pc }
                                    .missing_property(class, name.as_bytes(), output, output_limit)?;
                            }
                            Value::Null
                        }
                    }},
                    _ if quiet.is_some()=>Value::Null,
                    value => {
                        let context = warning_source.ok_or(Error::UnsupportedOperands)?;
                        diagnostics::Context { source: context, body: trace_body, pc }
                            .scalar_property(value, name.as_bytes(), output, output_limit)?;
                        Value::Null
                    }
                };
                if active_method&&source.is_none()&&!scalar(&v){return Err(Error::UnsupportedValue);}
                write(&mut heap,&mut slots,*dst,v)?;
            },
            Instruction::PropertyUpdateGuard {object,name,value,increment}=>{
                if matches!((read_value!(*value)?,*increment),(Value::Int(i64::MAX),true)|(Value::Int(i64::MIN),false)){
                    let Value::Object(id)=read_value!(*object)? else{return Err(Error::UnsupportedOperands)};
                    if let Some(field)=class_authority::field(&heap,*id,name.as_bytes(),source,classes,current_scope!())?
                        .filter(|f|f.contract.is_some_and(|c|c.kind==ParameterKind::Int)) {
                        let owner=source.and_then(|s|s.layout.classes.get(field.owner)).ok_or(Error::InvalidProgram)?;
                        let (action,bound):(&[u8],&[u8])=if *increment{(b"increment",b"maximal")}else{(b"decrement",b"minimal")};
                        let ty=field.contract.ok_or(Error::InvalidProgram)?.name();
                        let message=ByteString::from_slices(&[b"Cannot ",action,b" property ",owner.as_bytes(),b"::$",name.as_bytes(),b" of type ",ty,b" past its ",bound,b" value"],limits.string_bytes,limits.string_bytes)?;
                        route_exception!('dispatch,Raised::Described{class:ThrowableClass::TypeError,terminal:Error::UncaughtThrown(ThrowableClass::TypeError),message,trace:None},None);
                    }
                }
            },
            Instruction::PropertySet { object, name, src } => {
                let Value::Object(id)=read_value!(*object)? else {return Err(Error::UnsupportedOperands);};
                let id=*id;
                if heap.closure_function(id)?.is_some(){
                    let message=ByteString::from_slices(&[b"Cannot create dynamic property Closure::$",name.as_bytes()],limits.string_bytes,limits.string_bytes)?;
                        route_exception!('dispatch,Raised::Described{class:ThrowableClass::Error,terminal:Error::UncaughtThrown(ThrowableClass::Error),message,trace:None},None);
                }
                if source.is_some() && !element_domain && !classes.is_empty() {
                    let scope=current_scope!();
                    let field=class_authority::field(&heap,id,name.as_bytes(),source,classes,scope)?;
                    if (field.is_some_and(|f|!f.permits(scope,&ancestors)) || heap.property_at(id,name.as_bytes(),field.map(|f|f.slot))?.is_none())
                        && !magic_property_active!(&stack,id,name,MagicAccess::Set)
                    {
                        if let Some(function)=classes::property_hook(&heap,id,classes,b"__set")?{
                            let value=read_value!(*src)?.share();
                            let read=MagicRead{receiver:id,name:name.share(),access:MagicAccess::Set,field:None,function};
                            magic_property_call!('dispatch,read,*src,Some(value));
                        }
                    }
                }
                let field=writable_field!('dispatch,id,name,b"modify");
                if field.is_none()&&source.is_some_and(|s|!s.layout.generators.is_empty()) {
                    let tag=heap.object_class(id)?;
                    if source.is_some_and(|s|s.layout.generator(tag).is_some()){
                        let message=ByteString::from_slices(&[b"Cannot create dynamic property Generator::$",name.as_bytes()],limits.string_bytes,limits.string_bytes)?;
                        route_exception!('dispatch,Raised::Described{class:ThrowableClass::Error,terminal:Error::UncaughtThrown(ThrowableClass::Error),message,trace:None},None);
                    }
                }
                let v=read_value!(*src)?;
                if !compound_value(v) || (active_method&&source.is_none()&&!scalar(v)) {return Err(Error::UnsupportedValue);}
                let v=if let Some((field,contract))=field.and_then(|f|f.contract.map(|c|(f,c))) {
                    let source=source.ok_or(Error::InvalidProgram)?;
                    let context=return_types::Context {heap:&heap,source,classes,ancestors:&ancestors,body:trace_body.unwrap_or(usize::MAX),pc};
                    let Some(value)=contract.verify(v,&context,limits.string_bytes,&mut cast_remaining,&mut trace_remaining,output,output_limit)? else {
                        let actual=match v {Value::Null=>b"null".as_slice(),Value::Bool(true) if contract.name()==b"false"=>b"true",
                            Value::Bool(false) if contract.name()==b"true"=>b"false",
                            Value::Bool(_)=>b"bool",Value::Int(_)=>b"int",Value::Float(_)=>b"float",Value::Bytes(_)=>b"string",Value::Array(_)=>b"array",Value::Object(id)=>trace::object_name(&heap,*id,Some(source.layout),classes)?,_=>return Err(Error::InvalidProgram)};
                        let owner=source.layout.classes.get(field.owner).ok_or(Error::InvalidProgram)?.as_bytes();
                        let message=ByteString::from_slices(&[b"Cannot assign ",actual,b" to property ",owner,b"::$",name.as_bytes(),b" of type ",contract.name()],limits.string_bytes,limits.string_bytes)?;
                        route_exception!('dispatch,Raised::Described {class:ThrowableClass::TypeError,terminal:Error::UncaughtThrown(ThrowableClass::TypeError),message,trace:None},None);
                    };
                    value
                }else{v.share()};
                let ty=if field.is_none() && source.is_some_and(|s|!s.layout.authority.types.is_empty()){
                    let index=usize::from(heap.object_class(id)?).wrapping_sub(1);
                    let ty=source.and_then(|s|s.layout.authority.types.get(index));
                    if ty.is_some_and(|t|t.readonly_class) && heap.property_at(id,name.as_bytes(),field.map(|f|f.slot))?.is_none(){
                        let owner=source.and_then(|s|s.layout.classes.get(index)).ok_or(Error::InvalidProgram)?;
                        let message=ByteString::from_slices(&[b"Cannot create dynamic property ",owner.as_bytes(),b"::$",name.as_bytes()],limits.string_bytes,limits.string_bytes)?;
                        route_exception!('dispatch,Raised::Described{class:ThrowableClass::Error,terminal:Error::UncaughtThrown(ThrowableClass::Error),message,trace:None},None);
                    }
                    ty
                }else{None};
                heap.set_property_permitted(id,name,&v,ty.is_some_and(|t|t.dynamic),field.map(|f|f.slot))?;
                if let Some(info)=field.filter(|f|f.readonly){
                    let bit=clone_bit!(id,info.slot);
                    if let Some(frame)=stack.last_mut(){frame.clone_written|=bit;}
                }
            },
            Instruction::MethodReceiver{dst,src,class}=>{
                let Value::Object(id)=read_value!(*src)? else{return Err(Error::UnsupportedOperands);};
                let id=*id;
                heap.charge_class_work(32)?;
                if !accepts_receiver(*class, heap.object_class(id)?) { return Err(Error::UnsupportedOperands); }
                write(&mut heap,&mut slots,*dst,Value::Object(id))?;
            },
            Instruction::MethodNamedReceiver { dst, src, name } => {
                let Value::Object(id) = read_value!(*src)? else { return Err(Error::UnsupportedOperands); };
                let id = *id;
                if let classes::MethodTarget::User(function)=classes::resolve_method(&heap,id,name,classes,source,class_authority::scope(source,trace_body),&ancestors)? {
                    method_authority!('dispatch,function,name.as_bytes());
                }
                if dst==src {
                    if !active_method || *dst!=0 || source.is_none() { return Err(Error::InvalidProgram); }
                    // Only a check; the original receiver stays in its immutable slot.
                }else{write(&mut heap, &mut slots, *dst, Value::Object(id))?;}
            },
            Instruction::CreateClosure { dst, function, captures } => {
                // The callee holds captured object identities in its own heap
                // node, never a borrowed method-frame receiver.
                if active_method && (*dst == 0 || captures.iter().any(|&(_, _, by_ref)| by_ref)) {
                    return Err(Error::InvalidProgram);
                }
                if heap.live_slots() >= next_gc {
                    collect_at_pressure(&mut heap, &slots, &stack, active_slots,
                        &mut next_gc, &mut gc_remaining, &suspended, active_closure, &[])?;
                }
                let mut values = Vec::new();
                crate::memory::reserve(&mut values, captures.len(), MAX_ARGS)?;
                for &(from, target, by_reference) in captures {
                    if by_reference {
                        // Upgrade the *original* lexical register to a heap
                        // reference, then retain that identity in the Closure.
                        // The enclosing frame may exit before invocation.
                        let raw = slots.get(from).ok_or(Error::InvalidSlot)?;
                        let id = heap.reference_for(raw)?;
                        replace_binding(&mut heap, &mut slots, &mut bindings,
                            from, Value::Reference(id), element_domain)?;
                        values.push((target, Value::Reference(id)));
                    } else {
                        let value = read_value!(from)?.share();
                        values.push((target, value));
                    }
                }
                let object = heap.create_closure(*function, values)?;
                write(&mut heap, &mut slots, *dst, Value::Object(object))?;
            },
            Instruction::ExceptionHandler{dst,src}=>{
                let callback=if let Some(slot)=src{
                    let value=read_value!(*slot)?.share();
                    if !matches!(value,Value::Null){
                        let context=source.ok_or(Error::InvalidProgram)?;
                        match callables::resolve(&value,&heap,classes,context,class_authority::scope(source,trace_body),&ancestors,limits){
                            Ok(target)=>{
                                if target.method{method_authority!('dispatch,target.function,context.layout.bodies.get(target.function).ok_or(Error::InvalidFunction)?.name.as_bytes());}
                            }
                            Err(Error::UnsupportedOperands)=>{
                                let message=request::invalid_callback(&value,limits.string_bytes)?;
                                route_exception!('dispatch,Raised::Described{class:ThrowableClass::TypeError,terminal:Error::UncaughtThrown(ThrowableClass::TypeError),message,trace:None},Some((b"set_exception_handler".as_slice(),&[&value])));
                            }
                            Err(error)=>return Err(error)
                        }
                    }
                    Some(value)
                }else{None};
                let previous=request.set(&mut stack,&mut slots,callback)?;
                write(&mut heap,&mut slots,*dst,previous)?;
            },
            Instruction::ShutdownRegister{args}=>{
                let callback=read_value!(args[0])?.share();
                let context=source.ok_or(Error::InvalidProgram)?;
                let target=callables::resolve(&callback,&heap,classes,context,class_authority::scope(source,trace_body),&ancestors,limits)?;
                if target.method{method_authority!('dispatch,target.function,context.layout.bodies.get(target.function).ok_or(Error::InvalidFunction)?.name.as_bytes());}
                request.register(&mut stack,&mut slots,&heap,args)?;
            },
            Instruction::TrackDestructor{src}=>{
                let Value::Object(id)=read_value!(*src)? else{return Err(Error::InvalidProgram)};
                let id=*id;
                let index=usize::from(heap.object_class(id)?).checked_sub(1).ok_or(Error::InvalidProgram)?;
                let class=classes.get(index).ok_or(Error::InvalidProgram)?;
                heap.charge_class_work(class.methods.len()+1)?;
                let function=classes::find_method(class,b"__destruct",true).ok_or(Error::InvalidFunction)?.function;
                request.track(&mut stack,&mut slots,id,function)?;
            },
            Instruction::RequestEnd{base}=>{
                if request.status!=0{return Err(Error::ExitStatus(request.status))}
                let result=slots.get(*base).ok_or(Error::InvalidSlot)?;
                return Ok(if matches!(result,Value::Undefined){Value::Null}else{result.share()})
            },
            Instruction::HandlerSet{dst,src,root,level}=>{
                let callback=read_value!(*src)?.share();
                let Value::Int(mask)=read_value!(*level)? else{return Err(Error::UnsupportedOperands)};
                let mask=*mask;
                if !matches!(callback,Value::Null){
                    let context=source.ok_or(Error::InvalidProgram)?;
                    let target=callables::resolve(&callback,&heap,classes,context,class_authority::scope(source,trace_body),&ancestors,limits)?;
                    if target.method{method_authority!('dispatch,target.function,context.layout.bodies.get(target.function).ok_or(Error::InvalidFunction)?.name.as_bytes());}
                }
                let previous=user_handlers.install(&mut stack,&mut slots,*root,callback,mask)?;
                write(&mut heap,&mut slots,*dst,previous)?;
            },
            Instruction::HandlerRestore{dst}=>{
                user_handlers.restore(&mut stack,&mut slots)?;
                write(&mut heap,&mut slots,*dst,Value::Bool(true))?;
            },
            Instruction::DiagnosticPrepare{base,src,level,event}=>{
                let level=match level{
                    Some(slot)=>match read_value!(*slot)?{Value::Int(n)=>*n,_=>return Err(Error::UnsupportedOperands)},
                    None=>0
                };
                if matches!(event,DiagnosticEvent::User)&&!matches!(level,256|512|1024|16384){
                    let message=ByteString::from_bytes(b"trigger_error(): Argument #2 ($error_level) must be one of E_USER_ERROR, E_USER_WARNING, E_USER_NOTICE, or E_USER_DEPRECATED",limits.string_bytes)?;
                    route_exception!('dispatch,Raised::Described{class:ThrowableClass::ValueError,terminal:Error::UncaughtThrown(ThrowableClass::ValueError),message,trace:None},None);
                }
                let context=diagnostics::Context{source:source.ok_or(Error::InvalidProgram)?,body:trace_body,pc};
                user_handlers.prepare(&heap,&mut slots,&stack,context,*base,*src,*event,level,limits.string_bytes,&mut string_update_remaining)?;
            },
            Instruction::DiagnosticFinish{base}=>{
                handlers::finish(&mut slots,*base,warning_source.and_then(|s|s.settings),output,output_limit)?;
            },
            Instruction::RequestCall{dst,args,..}|Instruction::Drain{dst,args,..}
            | Instruction::HandlerCall{dst,args,..}|Instruction::CloneCall{dst,args}|Instruction::DebugCall {dst,args} | Instruction::Call { dst, args, .. } | Instruction::MethodCall { dst, args, .. }
            | Instruction::MethodNamedCall { dst, args, .. } | Instruction::DynamicCall { dst, args, .. } => {
                let mut args=if matches!(instr,Instruction::RequestCall{..}){
                    let Some(count)=request.poll(&mut slots)? else{pc+=1;continue};
                    args.get(..count).ok_or(Error::InvalidProgram)?
                }else{args.as_slice()};
                let mut magic_key=None;
                let (function, next_method, bound_receiver, target_closure) = match instr {
                    Instruction::Drain{shutdown,..}=>{
                        replace(&mut slots,args[0],Value::Undefined)?;
                        let Some((id,function))=request.take(&heap,&mut stack,&mut slots,&suspended,active_closure,*shutdown,&mut gc_remaining)? else{pc+=1;continue};
                        replace(&mut slots,args[0],Value::Object(id))?;
                        (function,true,None,None)
                    },
                    Instruction::Call { function, .. } => {
                        if let Some(context)=source.filter(|s|!s.layout.authority.method_visibility.is_empty()) {
                            let name=context.layout.bodies.get(*function).ok_or(Error::InvalidProgram)?.name.as_bytes();
                            method_authority!('dispatch,*function,name);
                        }
                        (*function,false,None,None)
                    },
                    Instruction::RequestCall{callable,..}|Instruction::HandlerCall{callable,..}|Instruction::DynamicCall { callable, .. } => {
                        let handling=matches!(instr,Instruction::HandlerCall{..});
                        if handling && matches!(read_value!(*callable)?,Value::Null){
                            write(&mut heap,&mut slots,*dst,Value::Bool(false))?;
                            pc=pc.checked_add(1).ok_or(Error::InvalidTarget)?;
                            continue
                        }
                        // Snapshot the callable before class-work charging or frame creation.
                        let mut callback = read_value!(*callable)?.share();
                        if matches!(instr,Instruction::DynamicCall{..}) && matches!(&callback,Value::Bytes(n) if n.as_bytes().eq_ignore_ascii_case(b"call_user_func")){
                            let (first,rest)=args.split_first().ok_or(Error::ArgumentCount)?;
                            callback=read_value!(*first)?.share();
                            args=rest;
                        }
                        let context = source.ok_or(Error::InvalidProgram)?;
                        if let (Instruction::DynamicCall{..},Value::Bytes(name),[arg])=(instr,&callback,args){
                            let n=name.as_bytes().strip_prefix(b"\\").unwrap_or(name.as_bytes());
                            let value=read_value!(*arg)?;
                            use TypeOperation::*;
                            let result=match TypeOperation::named(n){
                                Some(op @ (IsNull|IsBool|IsInt|IsFloat|IsString|IsArray|IsObject|IsScalar|IsNumeric|GetType|Upper|Lower|ArrayIsList|IsFinite|IsNan|IsInfinite))=>
                                    Some(type_inspection::evaluate(op,value,limits.string_bytes,&mut string_operation_remaining,&mut cast_remaining)?),
                                _=>match value{
                                    Value::Array(a) if n.eq_ignore_ascii_case(b"current")=>Some(match a.entry(a.cursor()){Some((_,v))=>heap.dereference(v)?.share(),None=>Value::Bool(false)}),
                                    Value::Bytes(s) if n.eq_ignore_ascii_case(b"strlen")=>Some(Value::Int(s.len() as i64)),
                                    Value::Array(a) if n.eq_ignore_ascii_case(b"count") || n.eq_ignore_ascii_case(b"sizeof")=>Some(Value::Int(a.len() as i64)),
                                    _=>None
                                }
                            };
                            if let Some(v)=result{
                                write(&mut heap,&mut slots,*dst,v)?;
                                pc+=1;
                                continue
                            }
                        }
                        let target = match callables::resolve(
                            &callback, &heap, classes, context,
                            class_authority::scope(source, trace_body), &ancestors, limits,
                        ){
                            Err(Error::UnsupportedOperands) if matches!(instr,Instruction::DynamicCall{..})=>{
                                let direct=trace::site(context.layout,trace_body,pc).is_some_and(|s|s.direct);
                                let this=if !direct && active_method{
                                    let Value::Object(id)=read_value!(0)? else{return Err(Error::InvalidProgram)};
                                    Some(*id)
                                }else{None};
                                let relative=if direct{None}else{match &callback{
                                    Value::Bytes(raw) if raw.as_bytes().get(..6).is_some_and(|p|p.eq_ignore_ascii_case(b"self::"))=>Some(&raw.as_bytes()[6..]),
                                    Value::Array(a) if a.len()==2 && matches!(a.get(&ArrayKey::int(0)),Some(Value::Bytes(n)) if n.as_bytes().eq_ignore_ascii_case(b"self"))=>{
                                        match a.get(&ArrayKey::int(1)){Some(Value::Bytes(n))=>Some(n.as_bytes()),_=>None}
                                    },
                                    _=>None
                                }};
                                let converted;
                                let callback=if let Some(member)=relative{
                                    let Some(scope)=class_authority::scope(source,trace_body) else{
                                        let message=ByteString::from_bytes(b"call_user_func(): Argument #1 ($callback) must be a valid callback, cannot access \"self\" when no class scope is active",limits.string_bytes)?;
                                        route_exception!('dispatch,Raised::Described{class:ThrowableClass::TypeError,terminal:Error::UncaughtThrown(ThrowableClass::TypeError),message,trace:None},None);
                                    };
                                    if warning_source.is_some_and(|s|s.settings.is_some_and(|ini|ini.displays(crate::ini::Settings::E_DEPRECATED))){
                                        let line=trace::site(context.layout,trace_body,pc).ok_or(Error::InvalidProgram)?.line;
                                        diagnostics::render_at(output,output_limit,context.file,line,b"\nDeprecated: ",&[b"Use of \"self\" in callables is deprecated"])?;
                                    }
                                    let owner=context.layout.classes.get(scope).ok_or(Error::InvalidProgram)?;
                                    converted=Value::Bytes(ByteString::from_slices(&[owner.as_bytes(),b"::",member],limits.string_bytes,limits.string_bytes)?);
                                    &converted
                                }else{&callback};
                                let resolved=if relative.is_some(){match callables::resolve(callback,&heap,classes,context,class_authority::scope(source,trace_body),&ancestors,limits){
                                    Ok(t)=>Some(t),Err(Error::UnsupportedOperands)=>None,Err(e)=>return Err(e)
                                }}else{None};
                                if let Some(target)=resolved{target}
                                else if let Some((target,key))=callables::magic(callback,this,&heap,classes,context,&ancestors,limits)? {
                                    if element_domain{return Err(Error::UnsupportedOperands);}
                                    magic_key=Some(key);
                                    target
                                }else{
                                if !direct && !has_handlers && !php_fatal {return Err(Error::UnsupportedOperands);}
                                let message=callables::invalid_dynamic(callback,&heap,classes,context,direct,stack.is_empty(),limits.string_bytes)?;
                                let class=if !direct && (matches!(callback,Value::Array(_))||matches!(callback,Value::Bytes(s) if s.as_bytes().windows(2).any(|w|w==b"::"))){ThrowableClass::TypeError}else{ThrowableClass::Error};
                                route_exception!('dispatch,Raised::Described{class,terminal:Error::UncaughtThrown(class),message,trace:None},None);
                                }
                            }
                            other=>other?
                        };
                        let function = target.function;
                        let f = functions.get(function).ok_or(Error::InvalidFunction)?;
                        if f.ref_mask != 0 { return Err(Error::ReferenceArgument); }
                        let supplied = if magic_key.is_some(){2}else{args.len()}.checked_add(usize::from(target.receiver.is_some())).ok_or(Error::ArgumentCount)?;
                        if magic_key.is_some() && supplied!=f.params {return Err(Error::ArgumentCount);}
                        let body = context.layout.bodies.get(function).ok_or(Error::InvalidProgram)?;
                        if body.variadic {
                            // The closed reference-table domain has a separate
                            // ownership protocol; do not feed it a fresh rest table.
                            if target.method || active_method || element_domain {
                                return Err(Error::UnsupportedOperands);
                            }
                            if supplied > MAX_ARGS { return Err(Error::ArgumentCount); }
                        } else if !handling && !matches!(instr,Instruction::RequestCall{..}) && supplied > f.params && !(php_fatal && target.closure.is_some()) { return Err(Error::ArgumentCount); }
                        if target.method {
                            let name = context.layout.bodies.get(function).ok_or(Error::InvalidProgram)?.name.as_bytes();
                            method_authority!('dispatch,function,name);
                        }
                        (function,target.receiver.is_some(),target.receiver,target.closure)
                    },
                    Instruction::CloneCall{..}=>{
                        let Value::Object(id)=read_value!(args[0])? else{return Err(Error::InvalidProgram)};
                        let tag=usize::from(heap.object_class(*id)?);
                        heap.charge_class_work(32)?;
                        let Some(method)=classes.get(tag.wrapping_sub(1)).and_then(|class|classes::find_method(class,b"__clone",true)) else{pc+=1;continue};
                        let function=method.function;
                        method_authority!('dispatch,function,b"__clone");
                        (function,true,None,None)
                    },
                    Instruction::DebugCall { .. } => {
                        let value=read_value!(args[0])?;
                        let hook=match value {
                            Value::Object(id)=>classes::debug_hook(&heap,*id,classes)?,
                            _=>None,
                        };
                        let Some(function)=hook else {
                            var_dump::append(output,value,output_limit,&heap,source,classes)?;
                            pc=pc.checked_add(1).ok_or(Error::InvalidTarget)?;
                            continue;
                        };
                        method_authority!('dispatch,function,b"__debugInfo");
                        (function,true,None,None)
                    },
                    Instruction::MethodCall { class, function, .. } => {
                        let Value::Object(id) = read(&heap, &slots, args[0])? else { return Err(Error::UnsupportedOperands); };
                        heap.charge_class_work(32)?;
                        if !accepts_receiver(*class, heap.object_class(*id)?) { return Err(Error::UnsupportedOperands); }
                        if let Some(context)=source.filter(|s|!s.layout.authority.method_visibility.is_empty()) {
                            let name=context.layout.bodies.get(*function).ok_or(Error::InvalidProgram)?.name.as_bytes();
                            method_authority!('dispatch,*function,name);
                        }
                        (*function, true, None, None)
                    },
                    Instruction::MethodNamedCall { name, .. } => {
                        let Value::Object(id) = read(&heap, &slots, args[0])? else { return Err(Error::UnsupportedOperands); };
                        match classes::resolve_method(&heap, *id, name, classes, source, class_authority::scope(source,trace_body), &ancestors)? {
                            classes::MethodTarget::User(function) => { method_authority!('dispatch,function,name.as_bytes()); (function,true,None,None) },
                            classes::MethodTarget::Throwable(method, data) => {
                                if args.len() != 1 { return Err(Error::ArgumentCount); }
                                let result = match method {
                                    classes::ThrowableMethod::Message => Value::Bytes(data.message(limits.string_bytes)?),
                                    classes::ThrowableMethod::Code => Value::Int(data.code),
                                    classes::ThrowableMethod::Previous => data.previous(),
                                    classes::ThrowableMethod::Severity if data.class()==ThrowableClass::ErrorException=>Value::Int(heap.throwable_trace(*id).map_or(1,|t|t.severity)),
                                    classes::ThrowableMethod::Severity=>return Err(Error::UnsupportedOperands),
                                    classes::ThrowableMethod::File => Value::Bytes(match heap.throwable_trace(*id).and_then(|t|t.filename.as_ref()){Some(b)=>b.share(),None=>throwable_file.read()?}),
                                    classes::ThrowableMethod::Line => {
                                        Value::Int(i64::from(heap.throwable_trace(*id).map_or(0, |entry| entry.line)))
                                    },
                                    classes::ThrowableMethod::TraceString => {
                                        Value::Bytes(trace::as_string(
                                            heap.throwable_trace(*id), &mut main_trace_string,
                                            limits.string_bytes, &mut trace_remaining,
                                        )?)
                                    },
                                    classes::ThrowableMethod::ToString => {
                                        let text = trace::render(&heap, *id, file, false, limits.string_bytes, &mut trace_remaining)?;
                                        Value::Bytes(ByteString::from_bytes(&text, limits.string_bytes)?)
                                    },
                                };
                                write(&mut heap, &mut slots, *dst, result)?;
                                pc = pc.checked_add(1).ok_or(Error::InvalidTarget)?;
                                continue;
                            }
                        }
                    },
                    _ => return Err(Error::InvalidProgram),
                };
                let f = functions.get(function).ok_or(Error::InvalidFunction)?;
                let receiver_offset = usize::from(bound_receiver.is_some());
                let supplied_count = if magic_key.is_some(){2+receiver_offset}else{args.len().checked_add(receiver_offset).ok_or(Error::ArgumentCount)?};
                // Static Call already contains a compiler-packed variadic array.
                // Only the dynamic positional ABI materializes a new rest table.
                let dynamic = matches!(instr, Instruction::DynamicCall { .. }|Instruction::HandlerCall{..}|Instruction::RequestCall{..});
                let body = if dynamic { source.and_then(|source| source.layout.bodies.get(function)) } else { None };
                let dynamic_rest = dynamic && body.is_some_and(|body| body.variadic);
                let fixed = f.params.checked_sub(usize::from(dynamic_rest)).ok_or(Error::InvalidProgram)?;
                if !dynamic && supplied_count > fixed { return Err(Error::ArgumentCount); }
                let supplied_fixed = supplied_count.min(fixed);
                let positional_count = if dynamic { supplied_fixed.checked_sub(receiver_offset).ok_or(Error::InvalidProgram)? } else { args.len() };
                let omitted = if supplied_fixed != fixed && (next_method || dynamic) {
                    let body = body.or_else(|| source.and_then(|source| source.layout.bodies.get(function)))
                        .ok_or(Error::ArgumentCount)?;
                    let required=fixed.checked_sub(body.parameter_defaults.len()).ok_or(Error::InvalidProgram)?;
                    if php_fatal && supplied_fixed<required && matches!(instr,Instruction::DynamicCall{..}|Instruction::MethodNamedCall{..}){
                        let ctx=source.ok_or(Error::InvalidProgram)?;
                        let receiver=usize::from(next_method);
                        let n=supplied_fixed.checked_sub(receiver).ok_or(Error::InvalidProgram)?;
                        let owner=body.class.and_then(|c|ctx.layout.classes.get(c)).map_or(b"".as_slice(),|s|s.as_bytes());
                        let sep=if owner.is_empty(){b"".as_slice()}else{b"::"};
                        let closure=trace::closure_name(body,ctx,limits.string_bytes,&mut trace_remaining)?;
                        let name=closure.as_ref().map_or(ctx.layout.display_name(body),ByteString::as_bytes);
                        let line=trace::site(ctx.layout,trace_body,pc).ok_or(Error::InvalidProgram)?.line;
                        let message=ByteString::from_slices(&[b"Too few arguments to function ",owner,sep,name,b"(), ",
                            integer_bytes(n as i64,&mut [0;20]),b" passed in ",ctx.file,b" on line ",integer_bytes(i64::from(line),&mut [0;20]),
                            if required==fixed && !body.variadic{b" and exactly "}else{b" and at least "},
                            integer_bytes((required-receiver) as i64,&mut [0;20]),b" expected"],limits.string_bytes,limits.string_bytes)?;
                        let mut values=Vec::new();
                        values.try_reserve_exact(n).map_err(|_|Error::ResourceLimit)?;
                        for &arg in args.iter().skip(receiver.checked_sub(receiver_offset).ok_or(Error::InvalidProgram)?){values.push(read_value!(arg)?);}
                        let called=ByteString::from_slices(&[owner,sep,name],limits.string_bytes,limits.string_bytes)?;
                        let mut trace=trace::capture(ctx,trace::Active{body:trace_body,pc,slots:&slots},&stack,&heap,Some((called.as_bytes(),&values)),&mut trace_remaining)?;
                        trace.line=body.declaration_line;
                        let class=ThrowableClass::ArgumentCountError;
                        route_exit!('dispatch,Action::Raise(Raised::Described{class,terminal:Error::UncaughtThrown(class),message,trace:Some(trace)}),pc);
                    }
                    // A direct named-method call already supplies its receiver
                    // as argument zero; a dynamic method supplies it separately.
                    callback_arguments::omitted(fixed, usize::from(next_method),
                        supplied_fixed, &body.parameter_defaults)?
                } else { &[] };
                if next_method {
                    for (index, arg) in args.iter().enumerate().skip(usize::from(bound_receiver.is_none())) {
                        if source.is_some() && matches!(read_value!(*arg)?,Value::Object(_)) {
                            // The caller will clear argument slots on return.
                            // A later allocation must trace other aliases first.
                            reclaim_objects=true;
                        }
                        if !scalar(read_value!(*arg)?) &&
                            !(source.is_some() && f.ref_mask==0 && compound_value(read_value!(*arg)?)) &&
                            !matches!(instr,Instruction::RequestCall{..}) &&
                            !(index+receiver_offset==2 && matches!(read_value!(*arg)?,Value::Array(_)) &&
                              source.and_then(|s|s.layout.bodies.get(function)).is_some_and(|b|b.name.as_bytes().eq_ignore_ascii_case(b"__call"))) &&
                            !f.code.iter().take_while(|entry| matches!(entry,
                                Instruction::VerifyParameter { .. } | Instruction::VerifyGeneralParameter { .. }))
                                .any(|entry| matches!(entry, Instruction::VerifyParameter { slot, .. } if *slot == index + receiver_offset))
                        {
                            return Err(Error::UnsupportedValue);
                        }
                    }
                }
                if active_method {
                    if source.is_none() && next_method && bound_receiver.is_none() && args.first()!=Some(&0) { return Err(Error::InvalidProgram); }
                    for arg in args.iter().skip(usize::from(next_method && bound_receiver.is_none())) {
                        if !scalar(read_value!(*arg)?) && !(source.is_some() && f.ref_mask==0 && compound_value(read_value!(*arg)?)) { return Err(Error::UnsupportedValue); }
                    }
                }
                if stack.len() >= MAX_CALL_DEPTH { return Err(Error::CallDepth); }
                let next_total = active_slots.checked_add(f.slots).ok_or(Error::ResourceLimit)?;
                if next_total > MAX_ACTIVE_SLOTS { return Err(Error::ResourceLimit); }
                let rest = if dynamic_rest {
                    let mut table = empty_array(mode);
                    for arg in args.iter().skip(positional_count) {
                        let value = read_value!(*arg)?;
                        if !compound_value(value) { return Err(Error::UnsupportedValue); }
                        table.append(value.share()).map_err(|(error, _)| Error::Data(error))?;
                    }
                    Some(table)
                } else { None };
                let mut next = frame_storage.acquire(f.slots)?;
                let mut next_bindings = 0usize;
                if let Some(receiver) = bound_receiver {
                    replace(&mut next, 0, Value::Object(receiver))?;
                }
                if let Some(key)=magic_key {
                    let mut table=empty_array(mode);
                    for arg in args{
                        let value=read_value!(*arg)?;
                        if !compound_value(value){return Err(Error::UnsupportedValue);}
                        table.append(value.share()).map_err(|(e,_)|Error::Data(e))?;
                    }
                    replace(&mut next,receiver_offset,Value::Bytes(key))?;
                    replace(&mut next,receiver_offset+1,Value::Array(table))?;
                }else{
                for (argument_index, arg) in args.iter().take(positional_count).enumerate() {
                    let i = argument_index + receiver_offset;
                    if element_domain {
                        // Validated domain: unique temporary arguments, immediately
                        // cleared after Call. Transfer ownership, not the payload.
                        let source=slots.get_mut(*arg).ok_or(Error::InvalidSlot)?;
                        if f.ref_mask & (1u32<<i)!=0 {
                            if !matches!(source,Value::Reference(_)){return Err(Error::ReferenceArgument);}
                            let payload=heap.dereference(source)?;
                            if !scalar(payload)&&!matches!(payload,Value::Array(_)){return Err(Error::UnsupportedValue);}
                            bindings=bindings.checked_sub(1).ok_or(Error::InvalidProgram)?;
                            next_bindings=next_bindings.checked_add(1).ok_or(Error::ResourceLimit)?;
                            // One live register link moves between frames; the
                            // heap's total register count does not change.
                        } else if !scalar(source)&&!matches!(source,Value::Array(_)){return Err(Error::InvalidProgram);}
                        let value=std::mem::replace(source,Value::Undefined);
                        replace(&mut next,i,value)?;
                        continue;
                    }
                    let value=if f.ref_mask & (1u32 << i) != 0 {
                        let raw=slots.get(*arg).ok_or(Error::InvalidSlot)?;
                        let Value::Reference(id)=raw else {return Err(Error::ReferenceArgument);};
                        if !compound_value(heap.dereference(raw)?) {return Err(Error::UnsupportedValue);}
                        Value::Reference(*id)
                    } else {read_value!(*arg)?.share()};
                    if matches!(value,Value::Reference(_)) {
                        replace_binding(&mut heap,&mut next,&mut next_bindings,i,value,element_domain)?;
                    } else { replace(&mut next,i,value)?; }
                }
                }
                for (index, value) in (supplied_fixed..).zip(omitted) {
                    if !scalar(value) || f.ref_mask & (1u32 << index) != 0 { return Err(Error::InvalidProgram); }
                    replace(&mut next, index, value.share())?;
                }
                if let Some(table) = rest {
                    replace(&mut next, fixed, Value::Array(table))?;
                }
                if let Some(id) = target_closure {
                    // Detach a bounded snapshot before acquiring mutable heap
                    // access for the register binding accounting.
                    let mut entries = Vec::new();
                    {
                        let captures = heap.closure_captures(id)?.ok_or(Error::InvalidProgram)?;
                        crate::memory::reserve(&mut entries, captures.len(), MAX_ARGS)?;
                        entries.extend(captures.iter().map(|(slot, value)| (*slot, value.share())));
                    }
                    for (slot, value) in entries {
                        if slot < f.params || slot >= f.slots { return Err(Error::InvalidProgram); }
                        if matches!(value, Value::Reference(_)) {
                            replace_binding(&mut heap, &mut next, &mut next_bindings,
                                slot, value, element_domain)?;
                        } else { replace(&mut next, slot, value)?; }
                    }
                }
                crate::memory::reserve(&mut stack,1,MAX_CALL_DEPTH)?;
                let resume = pc.checked_add(1).ok_or(Error::InvalidTarget)?;
                stack.push(SavedFrame { magic_read:None,clone_written:0, request_argc: args.len(), slots, bindings, code: program, resume, dst: *dst, method: active_method, finally: active_finally, trace_body, closure: active_closure });
                active_closure = target_closure;
                active_method=next_method;
                active_finally=function_finally[function];
                trace_body=Some(function);
                slots = next; bindings = next_bindings; program = &f.code; active_slots = next_total; pc = 0; continue;
            },
            Instruction::DynamicArrayCall { dst, callable, arguments } => {
                // Snapshot the callable and its ordered argument table before
                // resolving a target or switching frames. A source table never
                // becomes an alias to the callee's writable registers.
                let callback = read_value!(*callable)?.share();
                let raw = read_value!(*arguments)?;
                let Value::Array(table) = raw else {
                    if !php_fatal && !has_handlers{return Err(Error::UnsupportedOperands);}
                    let ty:&[u8]=match raw{Value::Null=>b"null",Value::Bytes(_)=>b"string",Value::Bool(_)=>b"bool",Value::Int(_)=>b"int",Value::Float(_)=>b"float",Value::Object(id)=>trace::object_name(&heap,*id,source.map(|s|s.layout),classes)?,_=>return Err(Error::UnsupportedOperands)};
                    let message=ByteString::from_slices(&[b"call_user_func_array(): Argument #2 ($args) must be of type array, ",ty,b" given"],limits.string_bytes,limits.string_bytes)?;
                    route_exception!('dispatch,Raised::Described{class:ThrowableClass::TypeError,terminal:Error::UncaughtThrown(ThrowableClass::TypeError),message,trace:None},None);
                };
                if matches!(&callback,Value::Bytes(s) if s.as_bytes().eq_ignore_ascii_case(b"var_dump")) && !table.is_empty(){
                    for i in 0..table.len(){
                        let (key,v)=table.entry(i).ok_or(Error::InvalidProgram)?;
                        if key.as_int().is_none(){return Err(Error::UnsupportedOperands)}
                        var_dump::append(output,heap.dereference(v)?,output_limit,&heap,source,classes)?;
                    }
                    write(&mut heap,&mut slots,*dst,Value::Null)?;
                    pc+=1;
                    continue
                }
                if table.len() > MAX_ARGS { return Err(Error::ArgumentCount); }
                let context = source.ok_or(Error::InvalidProgram)?;
                let target = callables::resolve(
                    &callback, &heap, classes, context,
                    class_authority::scope(source, trace_body), &ancestors, limits,
                )?;
                let function = target.function;
                let f = functions.get(function).ok_or(Error::InvalidFunction)?;
                if f.ref_mask != 0 { return Err(Error::ReferenceArgument); }
                let receiver_offset = usize::from(target.receiver.is_some());
                let body = context.layout.bodies.get(function).ok_or(Error::InvalidProgram)?;
                if body.variadic && (target.method || active_method || element_domain) {
                    return Err(Error::UnsupportedOperands);
                }
                let fixed = f.params.checked_sub(usize::from(body.variadic)).ok_or(Error::InvalidProgram)?;
                let order = callback_arguments::bind(table, &body.parameter_names,
                    receiver_offset, f.params, &body.parameter_defaults, body.variadic)?;
                if target.method {
                    let name = body.name.as_bytes();
                    method_authority!('dispatch,function,name);
                }
                if stack.len() >= MAX_CALL_DEPTH { return Err(Error::CallDepth); }
                let next_total = active_slots.checked_add(f.slots).ok_or(Error::ResourceLimit)?;
                if next_total > MAX_ACTIVE_SLOTS { return Err(Error::ResourceLimit); }
                // All argument expressions have already run in caller order.
                // Materialize one bounded snapshot in formal order, filling
                // omitted slots from the effective declaration (not the caller).
                let mut values = Vec::new();
                crate::memory::reserve(&mut values, f.params - receiver_offset, MAX_ARGS)?;
                for (slot, origin) in order.fixed.iter().enumerate().take(fixed).skip(receiver_offset) {
                    let value = match *origin {
                        Some(index) => {
                            let (_, value) = table.entry(index).ok_or(Error::InvalidProgram)?;
                            heap.dereference(value)?
                        },
                        None => callback_arguments::default_at(fixed, receiver_offset,
                            slot, &body.parameter_defaults)?,
                    };
                    if !scalar(value) && !((target.closure.is_some() || body.variadic) && !active_method && compound_value(value)) {
                        return Err(Error::UnsupportedValue);
                    }
                    values.push(value.share());
                }
                if body.variadic {
                    let mut rest = empty_array(mode);
                    for index in 0..table.len() {
                        if order.extra_mask & (1u32 << index) == 0 { continue; }
                        let (key, raw) = table.entry(index).ok_or(Error::InvalidProgram)?;
                        let value = heap.dereference(raw)?;
                        if !compound_value(value) { return Err(Error::UnsupportedValue); }
                        if key.as_bytes().is_some() {
                            rest.set(key, value.share()).map_err(|(error, _)| Error::Data(error))?;
                        } else {
                            rest.append(value.share()).map_err(|(error, _)| Error::Data(error))?;
                        }
                    }
                    values.push(Value::Array(rest));
                }
                let mut next = frame_storage.acquire(f.slots)?;
                if let Some(receiver) = target.receiver {
                    replace(&mut next, 0, Value::Object(receiver))?;
                }
                for (index, value) in values.into_iter().enumerate() {
                    replace(&mut next, index + receiver_offset, value)?;
                }
                let mut next_bindings = 0usize;
                if let Some(id) = target.closure {
                    let mut entries = Vec::new();
                    {
                        let captures = heap.closure_captures(id)?.ok_or(Error::InvalidProgram)?;
                        crate::memory::reserve(&mut entries, captures.len(), MAX_ARGS)?;
                        entries.extend(captures.iter().map(|(slot, value)| (*slot, value.share())));
                    }
                    for (slot, value) in entries {
                        if slot < f.params || slot >= f.slots { return Err(Error::InvalidProgram); }
                        if matches!(value, Value::Reference(_)) {
                            replace_binding(&mut heap, &mut next, &mut next_bindings,
                                slot, value, element_domain)?;
                        } else { replace(&mut next, slot, value)?; }
                    }
                }
                crate::memory::reserve(&mut stack, 1, MAX_CALL_DEPTH)?;
                let resume = pc.checked_add(1).ok_or(Error::InvalidTarget)?;
                stack.push(SavedFrame { magic_read:None,clone_written:0, request_argc: 0, slots, bindings, code: program, resume, dst: *dst,
                    method: active_method, finally: active_finally, trace_body, closure: active_closure });
                active_closure = target.closure;
                active_method = target.receiver.is_some();
                active_finally = function_finally[function];
                trace_body = Some(function);
                slots = next;
                bindings = next_bindings;
                program = &f.code;
                active_slots = next_total;
                pc = 0;
                continue;
            },
            Instruction::DeclareGlobalConstant { name, src } => {
                let value = read_value!(*src)?;
                if !global_constants.insert(name, value, limits)? {
                    diagnostics::Context { source: source.ok_or(Error::InvalidProgram)?, body: trace_body, pc }
                        .constant_redefinition(name.as_bytes(), output, output_limit)?;
                }
            },
            Instruction::ReadGlobalConstant { dst, name, fallback } => {
                let mut value = global_constants.lookup(name.as_bytes(), limits)?;
                if value.is_none() {
                    if let Some(fallback) = fallback {
                        value = global_constants.lookup(fallback.as_bytes(), limits)?;
                    }
                }
                let Some(value) = value else {
                    let message = global_constants.undefined_message(name.as_bytes(), limits)?;
                    route_exception!('dispatch, Raised::Described {
                        class: ThrowableClass::Error, terminal: Error::UncaughtThrown(ThrowableClass::Error),
                        message, trace: None,
                    }, None);
                };
                if active_method && !scalar(&value) { return Err(Error::UnsupportedValue); }
                write(&mut heap, &mut slots, *dst, value)?;
            },
            Instruction::DefineGlobalConstant { dst, name, value, case_insensitive } => {
                let name_value = read_value!(*name)?;
                let value = read_value!(*value)?;
                let omitted = Value::Bool(false);
                let flag = match case_insensitive {
                    Some(slot) => read_value!(*slot)?,
                    None => &omitted,
                };
                let arguments = [name_value, value, flag];
                let arguments = &arguments[..2 + usize::from(case_insensitive.is_some())];
                let function: &[u8] = b"define";
                let name = constant_name_argument!('dispatch, function, b"constant_name", name_value, arguments);
                if matches!(flag, Value::Array(_)) {
                    let message = global_constants.message(
                        &[b"define(): Argument #3 ($case_insensitive) must be of type bool, array given"], limits,
                    )?;
                    route_exception!('dispatch, Raised::Described {
                        class: ThrowableClass::TypeError, terminal: Error::UncaughtThrown(ThrowableClass::TypeError),
                        message, trace: None,
                    }, Some((function, arguments)));
                }
                if !scalar(flag) { return Err(Error::UnsupportedValue); }
                let context = diagnostics::Context { source: source.ok_or(Error::InvalidProgram)?, body: trace_body, pc };
                if matches!(flag, Value::Null) {
                    context.null_builtin_argument(function, b"3", b"case_insensitive", b"bool", output, output_limit)?;
                }
                if truth(flag)? { context.constant_case_insensitive(output, output_limit)?; }
                if name.as_bytes().windows(2).any(|bytes| bytes == b"::") {
                    let message = global_constants.message(
                        &[b"define(): Argument #1 ($constant_name) cannot be a class constant"], limits,
                    )?;
                    route_exception!('dispatch, Raised::Described {
                        class: ThrowableClass::ValueError, terminal: Error::UncaughtThrown(ThrowableClass::ValueError),
                        message, trace: None,
                    }, Some((function, arguments)));
                }
                let inserted = name.as_bytes()!=b"__COMPILER_HALT_OFFSET__" && global_constants.insert(&name, value, limits)?;
                if !inserted { context.constant_redefinition(name.as_bytes(), output, output_limit)?; }
                write(&mut heap, &mut slots, *dst, Value::Bool(inserted))?;
            },
            Instruction::LookupGlobalConstant { dst, name, defined } => {
                let input = read_value!(*name)?;
                let function: &[u8] = if *defined { b"defined" } else { b"constant" };
                let parameter: &[u8] = if *defined { b"constant_name" } else { b"name" };
                let arguments = [input];
                let name = constant_name_argument!('dispatch, function, parameter, input, &arguments);
                // Dynamic lookups remove one leading global separator. The
                // registry itself preserves every byte of a defined name.
                let key = name.as_bytes().strip_prefix(b"\\").unwrap_or(name.as_bytes());
                if key.windows(2).any(|bytes| bytes == b"::") { return Err(Error::UnsupportedValue); }
                let value = if *defined {
                    Value::Bool(global_constants.contains(key, limits)?)
                } else {
                    match global_constants.lookup(key, limits)? {
                        Some(value) => value,
                        None => {
                            let message = global_constants.undefined_message(key, limits)?;
                            route_exception!('dispatch, Raised::Described {
                                class: ThrowableClass::Error, terminal: Error::UncaughtThrown(ThrowableClass::Error),
                                message, trace: None,
                            }, Some((function, &arguments)));
                        }
                    }
                };
                if active_method && !scalar(&value) { return Err(Error::UnsupportedValue); }
                write(&mut heap, &mut slots, *dst, value)?;
            },
            Instruction::Const { dst, value } => write(&mut heap,&mut slots,*dst,value.share())?,
            Instruction::Copy { dst, src } => { let v = read_value!(*src)?.share(); write_table_value(&mut heap,&mut slots,*dst,v,element_domain)?; },
            Instruction::MoveTemporary { dst, src } => {
                let source=slots.get_mut(*src).ok_or(Error::InvalidSlot)?;
                if !matches!(source,Value::Array(_)|Value::Bytes(_)) {return Err(Error::InvalidProgram);}
                let v=std::mem::replace(source,Value::Undefined);
                write_table_value(&mut heap,&mut slots,*dst,v,element_domain)?;
            },
            Instruction::NullsafeCheck { dst, src } => {
                // Ordinary PHP read: warn on undefined under the selected
                // diagnostic profile, and test *null*, not truthiness.
                let present = !matches!(read_value!(*src)?, Value::Null);
                write(&mut heap, &mut slots, *dst, Value::Bool(present))?;
            },
            Instruction::Presence { dst, src, empty } => {
                let v=read_raw(&heap,&slots,*src)?;
                let present=!matches!(v,Value::Undefined|Value::Null);
                let result=if *empty { !present || !truth(v)? } else { present };
                write(&mut heap,&mut slots,*dst,Value::Bool(result))?;
            },
            Instruction::QuietArrayGet { dst, array, key } => {
                let key=read_value!(*key)?;
                let v=match read_raw(&heap,&slots,*array)? {
                    Value::Array(a)=>match a.get(&offset_key!('dispatch,key,b"Cannot access offset of type ",b" in isset or empty")) {Some(v)=>heap.dereference(v)?.share(),None=>Value::Null},
                    Value::Bytes(s) => match string_offset::read(s, key, limits.string_bytes, &mut string_operation_remaining, &mut offset_reads) {
                        Ok(string_offset::OffsetRead::Present(value)) => Value::Bytes(value),
                        Ok(string_offset::OffsetRead::Missing(_)) => Value::Null,
                        // A textual key without an integer offset denotes absence
                        // in a quiet PHP read. Preserve budget and ordinary read errors.
                        Err(Error::UnsupportedOperands) if source.is_some_and(|s| s.settings.is_some())
                            && matches!(key, Value::Bytes(_)) => Value::Null,
                        Err(error) => return Err(error),
                    },
                    Value::Object(id) => object_offset!('dispatch,id),
                    _=>Value::Null,
                };
                write(&mut heap,&mut slots,*dst,v)?;
            },
            Instruction::Cast { dst, kind, src } => {
                if *kind==CastKind::Object && (reclaim_objects || heap.live_slots()>=next_gc){
                    reclaim_objects=false;
                    collect_at_pressure(&mut heap,&slots,&stack,active_slots,&mut next_gc,&mut gc_remaining,&suspended,active_closure,&[])?;
                }
                let input = read_value!(*src)?;
                let v = if *kind==CastKind::Object{
                    let copy=input.share();
                    cast_object(&mut heap,&copy,limits.string_bytes)?
                }else if *kind==CastKind::Array{
                    cast_array(&heap,input,source,mode,limits.string_bytes)?
                }else if let (CastKind::String, Value::Object(id)) = (kind, input) {
                    if heap.closure_function(*id)?.is_some(){
                        let message=ByteString::from_slices(&[b"Object of class Closure could not be converted to string"],limits.string_bytes,limits.string_bytes)?;
                        route_exception!('dispatch,Raised::Described{class:ThrowableClass::Error,terminal:Error::UncaughtThrown(ThrowableClass::Error),message,trace:None},None);
                    }
                    if heap.throwable(*id)?.is_none() { return Err(Error::UnsupportedOperands); }
                    let text = trace::render(&heap, *id, file, false, limits.string_bytes, &mut trace_remaining)?;
                    Value::Bytes(ByteString::from_bytes(&text, limits.string_bytes)?)
                } else {
                    scalar_cast::apply(*kind,input,limits.string_bytes,&mut cast_remaining)?
                };
                write(&mut heap,&mut slots,*dst,v)?;
            },
            Instruction::Unary { dst, op, src } => {
                let input=read_value!(*src)?;
                string_operation_work::unary(input,&mut string_operation_remaining)?;
                let v = match (unary(*op, input, limits.string_bytes), warning_source) {
                    (Err(Error::UnsupportedOperands), Some(source)) => {
                        let context = diagnostics::Context { source, body: trace_body, pc };
                        match (*op, input) {
                            (UnaryOp::BitNot, Value::Float(_)) => {
                                let value = integer_coercion::operator_operand(
                                    input, input.share(), context, output, output_limit,
                                )?;
                                unary(*op, &value, limits.string_bytes)?
                            }
                            (UnaryOp::Plus | UnaryOp::Minus, Value::Bytes(_)) => {
                                string_operation_work::unary(input, &mut string_operation_remaining)?;
                                match arithmetic_coercion::diagnostic_operand(input, limits.string_bytes,
                                    || context.non_numeric(output, output_limit)) {
                                    Ok(value) => unary(*op, &value, limits.string_bytes)?,
                                    Err(Error::UnsupportedOperands) => {
                                        let message = trace::operand_type_message(
                                            b"*", input, &Value::Int(1), &heap, Some(source.layout), classes, limits.string_bytes,
                                        )?;
                                        route_exception!('dispatch, Raised::Described { class: ThrowableClass::TypeError,
                                            terminal: Error::UnsupportedOperands, message, trace: None }, None);
                                    }
                                    Err(error) => return Err(error),
                                }
                            }
                            (UnaryOp::BitNot, _) => {
                                let message = trace::bitwise_not_message(
                                    input, &heap, Some(source.layout), classes, limits.string_bytes,
                                )?;
                                route_exception!('dispatch, Raised::Described { class: ThrowableClass::TypeError,
                                    terminal: Error::UnsupportedOperands, message, trace: None }, None);
                            }
                            _ => return Err(Error::UnsupportedOperands),
                        }
                    }
                    (result, _) => result?,
                };
                write(&mut heap,&mut slots,*dst,v)?;
            },
            Instruction::Truth { dst, src, negate } => {
                let v = truth(read_value!(*src)?)?;
                write(&mut heap,&mut slots,*dst,Value::Bool(v ^ *negate))?;
            },
            Instruction::Binary { dst, op, left, right } => {
                let a=read_value!(*left)?;
                let b=read_value!(*right)?;
                if matches!(op, Op::IncrementNumeric | Op::DecrementNumeric) {
                    if let Value::Bytes(s) = a {
                        string_increment::charge(&mut string_update_remaining,s.len())?;
                    }
                }
                let v=if let (Value::Int(x),Value::Int(y),Op::Add|Op::IncrementNumeric)=(a,b,*op){
                    x.checked_add(*y).map(Value::Int).unwrap_or_else(||Value::Float(*x as f64+*y as f64))
                }else if array_union::applies(*op,a,b) {
                    array_union::union(a,b,dst==left,&mut array_union_remaining)?
                } else if array_compare::applies_with_heap(*op,a,b) {
                    let distinct_enum=if let (Value::Object(x),Value::Object(y))=(a,b){
                        let tag=heap.object_class(*x)?;
                        x!=y&&tag>0&&tag<=64&&source.is_some_and(|s|s.layout.enum_mask&(1u64<<(tag-1))!=0)
                    }else{false};
                    if distinct_enum {
                        if *op==Op::Spaceship {Value::Int(1)}else{Value::Bool(*op==Op::LooseNe)}
                    }else{array_compare::compare_with_heap(*op,a,b,&mut comparison_remaining,limits.string_bytes,&heap)?}
                } else if strict_array::applies(*op,a,b) {
                    strict_array::compare(*op,a,b,&mut comparison_remaining)?
                } else if *op == Op::Concat && scalar(a) && scalar(b) {
                    scalar_cast::concat(a,b,limits.string_bytes,&mut cast_remaining)?
                } else if *op == Op::Concat && (matches!(a, Value::Object(_)) || matches!(b, Value::Object(_))) {
                    let mut string_operand = |input: &Value| -> Result<Value, Error> {
                        if let Value::Object(id) = input {
                            if heap.throwable(*id)?.is_none() { return Err(Error::UnsupportedOperands); }
                            let text = trace::render(&heap, *id, file, false, limits.string_bytes, &mut trace_remaining)?;
                            Ok(Value::Bytes(ByteString::from_bytes(&text, limits.string_bytes)?))
                        } else {
                            Ok(input.share())
                        }
                    };
                    let left = string_operand(a)?;
                    let right = string_operand(b)?;
                    scalar_cast::concat(&left,&right,limits.string_bytes,&mut cast_remaining)?
                } else {
                    if matches!(a,Value::Bytes(_)) || matches!(b,Value::Bytes(_)) {
                        comparison_work::charge(*op,a,b,&mut comparison_remaining)?;
                        string_operation_work::binary(*op,a,b,&mut string_operation_remaining)?;
                    }
                    let mut invalid_numeric_operand = false;
                    let result = match (binary(*op, a, b, limits.string_bytes), warning_source) {
                        (Err(Error::UnsupportedOperands), Some(source))
                            if matches!(op, Op::IncrementNumeric | Op::DecrementNumeric) && matches!(b, Value::Int(1)) =>
                        {
                            match a {
                                Value::Bytes(bytes) => {
                                    string_increment::charge(&mut string_update_remaining, bytes.len())?;
                                    let context = diagnostics::Context { source, body: trace_body, pc };
                                    string_increment::diagnostic_update(bytes, *op == Op::IncrementNumeric,
                                        limits.string_bytes, context, output, output_limit)
                                }
                                _ => Err(Error::UnsupportedOperands),
                            }
                        }
                        (Err(Error::UnsupportedValue), Some(source))
                            if matches!(op, Op::IncrementNumeric | Op::DecrementNumeric)
                                && matches!(a, Value::Object(_) | Value::Array(_)) && matches!(b, Value::Int(1)) =>
                        {
                            let operation = if *op == Op::IncrementNumeric { b"increment" } else { b"decrement" };
                            let message = trace::update_type_message(operation, a, &heap, Some(source.layout),
                                classes, limits.string_bytes)?;
                            route_exception!('dispatch, Raised::Described {
                                class: ThrowableClass::TypeError, terminal: Error::UnsupportedValue, message, trace: None,
                            }, None);
                        }
                        (Err(Error::UnsupportedOperands), Some(source))
                            if op.arithmetic_symbol().is_some()
                                && (matches!(a, Value::Bytes(_)) || matches!(b, Value::Bytes(_))
                                    || integer_coercion::binary_operator(*op)) =>
                        {
                            let context = diagnostics::Context { source, body: trace_body, pc };
                            // The retry can inspect the byte operands again. Charge that
                            // work separately against the same per-execution budget.
                            string_operation_work::numeric_pair(a, b, &mut string_operation_remaining)?;
                            let mut convert = |value| {
                                let converted = arithmetic_coercion::diagnostic_operand(
                                    value, limits.string_bytes, || context.non_numeric(output, output_limit),
                                );
                                invalid_numeric_operand = matches!(converted, Err(Error::UnsupportedOperands));
                                let converted = converted?;
                                if integer_coercion::binary_operator(*op) {
                                    integer_coercion::operator_operand(value, converted, context, output, output_limit)
                                } else {
                                    Ok(converted)
                                }
                            };
                            convert(a).and_then(|left| {
                                let right = convert(b)?;
                                binary(*op, &left, &right, limits.string_bytes)
                            })
                        }
                        (result, _) => result,
                    };
                    arithmetic_result!('dispatch, result, *op, a, b, invalid_numeric_operand)
                };
                write(&mut heap,&mut slots,*dst,v)?;
            },
            Instruction::ArrayNew { dst } => {
                let limit=if nested_domain{element_alias::nested::CHILD_LIMIT}else{ARRAY_ENTRIES};
                let a = match mode { ArrayMode::Contiguous => PhpArray::new(limit), ArrayMode::Segmented => PhpArray::new_segmented(limit) };
                write_table_value(&mut heap,&mut slots,*dst,Value::Array(a),element_domain)?;
            },
            Instruction::IntegerRange { dst, start, end, step } => {
                let Value::Int(start) = read_value!(*start)? else { return Err(Error::UnsupportedOperands); };
                let Value::Int(end) = read_value!(*end)? else { return Err(Error::UnsupportedOperands); };
                let step = if let Some(step) = step {
                    let Value::Int(step) = read_value!(*step)? else { return Err(Error::UnsupportedOperands); };
                    *step
                } else { 1 };
                let limit = if nested_domain { element_alias::nested::CHILD_LIMIT } else { ARRAY_ENTRIES };
                let values = match integer_range::plan(*start, *end, step, limit) {
                    Ok(values) => values,
                    Err(error) => {
                        let fault = match error {
                            integer_range::RangeFault::ZeroStep => ImplicitThrowable::RangeZeroStep,
                            integer_range::RangeFault::NegativeIncreasingStep => ImplicitThrowable::RangeNegativeIncreasingStep,
                            integer_range::RangeFault::StepExceedsSpan => ImplicitThrowable::RangeStepExceedsSpan,
                            integer_range::RangeFault::Capacity => return Err(Error::ResourceLimit),
                        };
                        route_exception!('dispatch, Raised::Implicit {
                            fault, terminal: Error::UncaughtThrown(ThrowableClass::ValueError), trace: None,
                        }, None);
                    }
                };
                range_remaining = range_remaining.checked_sub(values.len()).ok_or(Error::ResourceLimit)?;
                let array = PhpArray::from_packed_integers(values, limit, mode == ArrayMode::Segmented)?;
                write_table_value(&mut heap, &mut slots, *dst, Value::Array(array), element_domain)?;
            },
            Instruction::DestructureGet { dst, array, key } => {
                let source_value = read_value!(*array)?;
                let key_value = read_value!(*key)?;
                let value = match source_value {
                    Value::Array(table) => {
                        string_operation_work::unary(key_value, &mut string_operation_remaining)?;
                        let key = array_key(key_value)?;
                        match table.get(&key) {
                            Some(value) => heap.dereference(value)?.share(),
                            None => {
                                if warning_source.is_none() { return Err(Error::MissingArrayKey); }
                                if show_warnings {
                                    diagnostics::Context {
                                        source: warning_source.ok_or(Error::InvalidProgram)?,
                                        body: trace_body, pc,
                                    }.missing_key(&key, output, output_limit)?;
                                }
                                Value::Null
                            }
                        }
                    },
                    // Unlike ordinary dimension access, PHP list assignment
                    // from a scalar produces null without an offset warning.
                    value if scalar(value) => Value::Null,
                    Value::Object(id) => object_offset!('dispatch,id),
                    _ => return Err(Error::UnsupportedOperands),
                };
                write(&mut heap, &mut slots, *dst, value)?;
            },
            Instruction::ArrayGet { dst, array, key } => {
                let context = || warning_source.map(|source| diagnostics::Context { source, body: trace_body, pc });
                let (target, key) = if warning_source.is_some() {
                    let target = read_value!(*array)?;
                    (target, read_value!(*key)?)
                } else {
                    let key = read(&heap, &slots, *key)?;
                    (read(&heap, &slots, *array)?, key)
                };
                let converted;
                let key = match (target, key) {
                    (Value::Bytes(_), Value::Float(number)) if source.is_some_and(|s|s.settings.is_some()) => {
                        converted = string_index!(*number);
                        &converted
                    }
                    _ => key,
                };
                let v = match target {
                    Value::Bytes(s) => match string_offset::read(s, key, limits.string_bytes, &mut string_operation_remaining, &mut offset_reads)? {
                        string_offset::OffsetRead::Present(value) => Value::Bytes(value),
                        string_offset::OffsetRead::Missing(index) => {
                            if warning_source.is_none() { return Err(Error::MissingStringOffset); }
                            if show_warnings {
                                context().ok_or(Error::InvalidProgram)?.missing_offset(index, output, output_limit)?;
                            }
                            let empty = empty_offset_value.get_or_insert_with(|| ByteString::new(limits.string_bytes));
                            Value::Bytes(empty.share())
                        }
                    },
                    Value::Array(a) => {
                        let k = offset_key!('dispatch,key,b"Cannot access offset of type ",b" on array");
                        if let Some(element) = a.get(&k) {
                            heap.dereference(element)?.share()
                        } else {
                            if warning_source.is_none() { return Err(Error::MissingArrayKey); }
                            if show_warnings {
                                context().ok_or(Error::InvalidProgram)?.missing_key(&k, output, output_limit)?;
                            }
                            Value::Null
                        }
                    }
                    Value::Object(id)=>object_offset!('dispatch,id),
                    value => context().ok_or(Error::UnsupportedOperands)?.scalar_offset(value, output, output_limit)?,
                };
                write(&mut heap,&mut slots,*dst,v)?;
            },
            Instruction::DimensionAssign { root, property, parents, key, src, result } => {
                let v=read_value!(*src)?;
                if !compound_value(v) {return Err(Error::UnsupportedValue);}
                let v=v.share();
                let path=if element_domain{Vec::new()}else{read_keys(&heap,&slots,parents)?};
                // Preserve the raw final offset: array keys and string offsets differ.
                let mut k=read_value!(*key)?.share();
                if property.is_none() && parents.is_empty() && !element_domain {
                    if let Value::Float(number) = &k {
                        if source.is_some_and(|s|s.settings.is_some()) {
                            match read_raw(&heap,&slots,*root)? {
                                Value::Array(_)|Value::Undefined|Value::Null => k = Value::Int(float_offset!(*number)),
                                Value::Bytes(_) => k = string_index!(*number),
                                _ => {}
                            }
                        }
                    }
                    match read_raw(&heap,&slots,*root)? {
                        Value::Bytes(s) if (php_fatal || has_handlers)
                            && matches!(&k,Value::Int(i) if *i>=0 || i.unsigned_abs()<=s.len() as u64)
                            && matches!(&v,Value::Bytes(b) if b.len()==0) => {
                            let class = ThrowableClass::Error;
                            let message = ByteString::from_bytes(
                                b"Cannot assign an empty string to a string offset", limits.string_bytes)?;
                            route_exception!('dispatch,Raised::Described {
                                class, terminal:Error::UncaughtThrown(class), message, trace:None
                            },None);
                        }
                        Value::Object(id)=>object_offset!('dispatch,id),
                        Value::Array(_)|Value::Undefined|Value::Null if matches!(k,Value::Object(_)|Value::Array(_))=>{
                            offset_key!('dispatch,&k,b"Cannot access offset of type ",b" on array");
                        },
                        _=>{}
                    }
                }
                let mut context=dimension_assign::Context { mode, limit:limits.string_bytes, remaining:&mut string_operation_remaining };
                let assigned=if element_domain {
                    let result=result.is_some().then(||v.share());
                    if parents.is_empty(){
                        let key=array_key(&k)?;
                        element_alias::with_table(&mut heap,&mut slots,*root,|h,a|element_alias::assign(h,a,Some(key),v,&mut element_remaining))?;
                    }else{
                        let [p]=parents.as_slice() else{return Err(Error::InvalidProgram);};
                        let parent=element_alias::nested::key(read_value!(*p)?,&mut element_remaining)?;
                        let key=element_alias::nested::key(&k,&mut element_remaining)?;
                        let a=element_alias::nested::root(&mut slots,*root)?;
                        element_alias::nested::assign(&mut heap,a,&parent,Some(key),v,&mut element_remaining)?;
                    }
                    result
                } else if let Some(name)=property {
                    let Value::Object(id)=read_value!(*root)? else {return Err(Error::UnsupportedOperands);};
                    let id=*id;
                    let meta=writable_field!('dispatch,id,name,b"indirectly modify");
                    if meta.is_some_and(|f|f.contract.is_some_and(|c| c.kind != ParameterKind::Array)) { return Err(Error::UnsupportedOperands); }
                    if let Some(target)=heap.property_value_mut(id,name.as_bytes(),meta.map(|f|f.slot))? {
                        context.assign_optional_result(target,&path,&k,v,result.is_some())?
                    } else {
                        let mut target=Value::Null;
                        let assigned=context.assign_optional_result(&mut target,&path,&k,v,result.is_some())?;
                        heap.set_property(id,name,&target)?;
                        assigned
                    }
                } else {
                    let target=mutable_target(&mut heap,&mut slots,*root)?;
                    context.assign_optional_result(target,&path,&k,v,result.is_some())?
                };
                if let (Some(dst),Some(value))=(result,assigned){write(&mut heap,&mut slots,*dst,value)?;}
            },
            Instruction::ArraySet { array, key, src } => {
                let v = read_value!(*src)?;
                if !compound_value(v) { return Err(Error::UnsupportedValue); }
                let v = v.share();
                let k = match key { Some(k) => Some(if element_domain&&matches!(&v,Value::Array(_)){
                    element_alias::nested::key(read_value!(*k)?,&mut element_remaining)?
                 }else{offset_key!('dispatch,read_value!(*k)?,b"Cannot access offset of type ",b" on array")}), None => None };
                if element_domain {
                    match v {
                        Value::Array(child)=>{
                            let a=element_alias::nested::root(&mut slots,*array)?;
                            element_alias::nested::insert(a,k,child,&mut element_remaining)?;
                        },
                        v=>element_alias::with_table(&mut heap,&mut slots,*array,|h,a|element_alias::assign(h,a,k,v,&mut element_remaining))?,
                    }
                } else {
                    let target = mutable_target(&mut heap,&mut slots,*array)?;
                    dimension_store_result!('dispatch, set_array_value(target,&[],k,v,mode));
                }
            },
            Instruction::ArrayPathSet { array, parents, key, src } => {
                let v=read_value!(*src)?;
                if !compound_value(v) { return Err(Error::UnsupportedValue); }
                let v=v.share();
                if element_domain {
                    let [p]=parents.as_slice() else{return Err(Error::InvalidProgram);};
                    let parent=element_alias::nested::key(read_value!(*p)?,&mut element_remaining)?;
                    let k=match key{Some(k)=>Some(element_alias::nested::key(read_value!(*k)?,&mut element_remaining)?),None=>None};
                    let a=element_alias::nested::root(&mut slots,*array)?;
                    element_alias::nested::assign(&mut heap,a,&parent,k,v,&mut element_remaining)?;
                }else{
                    let path=read_keys(&heap,&slots,parents)?;
                    let k=match key { Some(k)=>Some(array_key(read_value!(*k)?)?),None=>None };
                    let target=mutable_target(&mut heap,&mut slots,*array)?;
                    dimension_store_result!('dispatch, set_array_value(target,&path,k,v,mode));
                }
            },
            Instruction::ArrayPathUnset { array, keys } => {
                if element_domain{
                    let [p,k]=keys.as_slice() else{return Err(Error::InvalidProgram);};
                    let parent=element_alias::nested::key(read_value!(*p)?,&mut element_remaining)?;
                    let key=element_alias::nested::key(read_value!(*k)?,&mut element_remaining)?;
                    let a=element_alias::nested::root(&mut slots,*array)?;
                    element_alias::nested::unset(&mut heap,a,&parent,&key,&mut element_remaining)?;
                }else{
                    let path=read_keys(&heap,&slots,keys)?;
                    let target=mutable_target(&mut heap,&mut slots,*array)?;
                    unset_array_value(target,&path)?;
                }
            },
            Instruction::PropertyArraySet { object, name, parents, key, src } => {
                let Value::Object(id)=read_value!(*object)? else {return Err(Error::UnsupportedOperands);};
                let id=*id;
                let v=read_value!(*src)?;
                if !compound_value(v) {return Err(Error::UnsupportedValue);}
                let v=v.share();
                let path=read_keys(&heap,&slots,parents)?;
                let k=match key {Some(k)=>Some(array_key(read_value!(*k)?)?),None=>None};
                let meta=writable_field!('dispatch,id,name,b"indirectly modify");
                if meta.is_some_and(|f|f.contract.is_some_and(|c|c.kind!=ParameterKind::Array)) { return Err(Error::UnsupportedOperands); }
                if let Some(target)=heap.property_value_mut(id,name.as_bytes(),meta.map(|f|f.slot))? {
                    dimension_store_result!('dispatch, set_array_value(target,&path,k,v,mode));
                } else {
                    let mut target=Value::Null;
                    set_array_value(&mut target,&path,k,v,mode)?;
                    heap.set_property(id,name,&target)?;
                }
            },
            Instruction::PropertyArrayUnset { object, name, keys } => {
                let Value::Object(id)=read_value!(*object)? else {return Err(Error::UnsupportedOperands);};
                let id=*id;
                let path=read_keys(&heap,&slots,keys)?;
                let meta=writable_field!('dispatch,id,name,b"indirectly modify");
                if meta.is_some_and(|f|f.contract.is_some_and(|c|c.kind!=ParameterKind::Array)) { return Err(Error::UnsupportedOperands); }
                if let Some(target)=heap.property_value_mut(id,name.as_bytes(),meta.map(|f|f.slot))? {unset_array_value(target,&path)?;}
            },
            Instruction::ObjectVars{dst,src}=>{
                let Value::Object(id)=read_value!(*src)? else{return Err(Error::UnsupportedOperands)};
                let properties=object_snapshot(&heap,*id,source,trace_body,&ancestors,mode)?;
                write(&mut heap,&mut slots,*dst,Value::Array(properties))?;
            },
            Instruction::ArrayCount { dst, array } => {
                if let Some(Value::Object(id))=slots.get(*array) {
                    let tag=heap.object_class(*id)?;
                    if source.is_some_and(|s|s.layout.generator(tag).is_some()){
                        let message=ByteString::from_bytes(b"count(): Argument #1 ($value) must be of type Countable|array, Generator given",limits.string_bytes)?;
                        route_exception!('dispatch,Raised::Described{class:ThrowableClass::TypeError,terminal:Error::UncaughtThrown(ThrowableClass::TypeError),message,trace:None},None);
                    }
                }
                let Value::Array(a) = read_value!(*array)? else { return Err(Error::UnsupportedOperands); };
                let n = i64::try_from(a.len()).map_err(|_| Error::ResourceLimit)?;
                write(&mut heap,&mut slots,*dst,Value::Int(n))?;
            },
            Instruction::Clear { slot } => {
                if !reclaim_objects && matches!(slots.get(*slot),Some(Value::Object(_))) && matches!(program.get(pc.wrapping_sub(1)),Some(Instruction::VarDump{..})){
                    reclaim_objects=true;
                }
                if !reclaim_objects && (method_allocations || source.is_some_and(|s|!s.layout.generators.is_empty())){
                    if let Some(Value::Object(id))=slots.get(*slot){
                        let tag=heap.object_class(*id)?;
                        reclaim_objects=method_allocations || source.is_some_and(|s|s.layout.generator(tag).is_some());
                    }
                }
                if bindings == 0 { replace(&mut slots,*slot,Value::Undefined)?; }
                else { replace_binding(&mut heap,&mut slots,&mut bindings,*slot,Value::Undefined,element_domain)?; }
            },
            Instruction::ArrayUnset { array, key } => {
                let k = offset_key!('dispatch,read_value!(*key)?,b"Cannot unset offset of type ",b" on array");
                if element_domain {
                    element_alias::with_table(&mut heap,&mut slots,*array,|h,a|element_alias::unset(h,a,&k,&mut element_remaining))?;
                } else {
                let target = mutable_target(&mut heap,&mut slots,*array)?;
                match target {
                    Value::Array(a) => { let _ = a.remove(&k)?; },
                    Value::Undefined | Value::Null => {},
                    _ => return Err(Error::UnsupportedOperands),
                }
                }
            },
            Instruction::LiveEdit{array,cursor,edit}=>{
                let Some(Value::Int(position))=slots.get(*cursor) else{return Err(Error::InvalidProgram)};
                let pos=usize::try_from(*position).map_err(|_|Error::InvalidProgram)?;
                match edit{
                    LiveEdit::Set(key,src)=>{
                        let k=key.map(|k|array_key(read(&heap,&slots,k)?)).transpose()?;
                        let v=read_value!(*src)?.share();
                        element_alias::with_table(&mut heap,&mut slots,*array,|h,a|element_alias::assign(h,a,k,v,&mut element_remaining))?;
                    }
                    LiveEdit::Remove(key)=>{
                        let k=array_key(read_value!(*key)?)?;
                        let before=element_alias::with_table(&mut heap,&mut slots,*array,|h,a|{
                            let before=element_alias::foreach_ref::before(a,pos,&k,&mut element_remaining)?;
                            element_alias::unset(h,a,&k,&mut element_remaining)?;
                            Ok(before)
                        })?;
                        if before{replace(&mut slots,*cursor,Value::Int((pos-1) as i64))?;}
                    }
                    LiveEdit::Snapshot(dst)=>{
                        let v=read_value!(*array)?.share();
                        write(&mut heap,&mut slots,*dst,v)?;
                    }
                }
            }
            Instruction::ForeachRefStart{array,cursor}=>{
                let Value::Array(a)=slots.get_mut(*array).ok_or(Error::InvalidSlot)? else{return Err(Error::InvalidProgram);};
                element_alias::foreach_ref::start(&heap,a,&mut element_remaining)?;
                // Cursor is an exclusive compiler slot, not a semantic variable.
                replace(&mut slots,*cursor,Value::Int(0))?;
            },
            Instruction::ForeachRefNext{array,cursor,key,value,end}=>{
                let Some(Value::Int(pos))=slots.get(*cursor) else{return Err(Error::InvalidProgram);};
                let index=usize::try_from(*pos).map_err(|_|Error::InvalidProgram)?;
                let next=pos.checked_add(1).ok_or(Error::ResourceLimit)?;
                let Some(Value::Array(a))=slots.get(*array) else{return Err(Error::InvalidProgram);};
                let Some((k,key_value))=element_alias::foreach_ref::fetch_key(a,index,key.is_some(),limits.string_bytes,&mut element_remaining)? else{pc=*end;continue;};
                // Root and old value destination remain real GC roots until the
                // new token has been published and the register is rebound.
                if heap.live_slots()>=next_gc {collect_at_pressure(&mut heap,&slots,&stack,active_slots,&mut next_gc,&mut gc_remaining,&suspended,active_closure, &[])?;}
                let Some(Value::Array(a))=slots.get_mut(*array) else{return Err(Error::InvalidProgram);};
                let id=element_alias::bind(&mut heap,a,k,&mut element_remaining)?;
                replace_binding(&mut heap,&mut slots,&mut bindings,*value,Value::Reference(id),element_domain)?;
                // Zend fetch binds value, then the compiled key assignment runs.
                if let (Some(dst),Some(k))=(key,key_value){write(&mut heap,&mut slots,*dst,k)?;}
                replace(&mut slots,*cursor,Value::Int(next))?;
            },
            Instruction::ForeachRefEnd{cursor}=>{
                // FE_FREE releases the iterator, NOT the last value binding.
                replace(&mut slots,*cursor,Value::Undefined)?;
            },
            Instruction::ForeachValueStart{array,snapshot,cursor}=>{
                let Some(Value::Array(a))=slots.get(*array) else{return Err(Error::InvalidProgram);};
                let owner=element_alias::foreach_ref::snapshot(&heap,a,&mut element_remaining)?;
                replace(&mut slots,*snapshot,Value::Array(owner))?;
                replace(&mut slots,*cursor,Value::Int(0))?;
            },
            Instruction::ForeachValueNext{snapshot,cursor,key,value,end}=>{
                let Some(Value::Int(pos))=slots.get(*cursor) else{return Err(Error::InvalidProgram);};
                let index=usize::try_from(*pos).map_err(|_|Error::InvalidProgram)?;
                let next=pos.checked_add(1).ok_or(Error::ResourceLimit)?;
                let Some(Value::Array(a))=slots.get(*snapshot) else{return Err(Error::InvalidProgram);};
                let Some((v,k))=element_alias::foreach_ref::fetch_value(&heap,a,index,key.is_some(),limits.string_bytes,&mut element_remaining)? else{pc=*end;continue;};
                // FE_FETCH_R assigns the scalar through an existing reference;
                // it never rebinds a destination to the source cell. The key
                // was captured before either write, then assigned after value.
                write(&mut heap,&mut slots,*value,v)?;
                if let (Some(dst),Some(k))=(key,k){write(&mut heap,&mut slots,*dst,k)?;}
                replace(&mut slots,*cursor,Value::Int(next))?;
            },
            Instruction::ForeachValueEnd{snapshot,cursor}=>{
                replace(&mut slots,*snapshot,Value::Undefined)?;
                replace(&mut slots,*cursor,Value::Undefined)?;
            },
            Instruction::ForeachNext { snapshot, cursor, key, value, end } => {
                let &Value::Int(pos) = read_value!(*cursor)? else { return Err(Error::InvalidProgram); };
                let index = usize::try_from(pos).map_err(|_| Error::InvalidProgram)?;
                // Each object iterator keeps its own cursor, but the receiver
                // remains live and may acquire additional public fields.
                let current;
                let snapshot_value=match read_value!(*snapshot)?{
                    Value::Object(id) if source.is_some()=>{
                        current=Value::Array(object_snapshot(&heap,*id,source,trace_body,&ancestors,mode)?);
                        &current
                    }
                    value=>value
                };
                let Value::Array(a) = snapshot_value else {
                    let source = warning_source.ok_or(Error::UnsupportedOperands)?;
                    diagnostics::Context { source, body: trace_body, pc }
                        .invalid_foreach(snapshot_value, output, output_limit)?;
                    pc = *end;
                    continue;
                };
                if index >= a.len() { pc=*end; continue; }
                let (k,v) = a.entry(index).ok_or(Error::InvalidProgram)?;
                if !compound_value(v) { return Err(Error::UnsupportedValue); }
                let v=v.share();
                let k=if key.is_some() {
                    Some(if let Some(n)=k.as_int(){Value::Int(n)}else{
                        Value::Bytes(ByteString::from_bytes(k.as_bytes().ok_or(Error::InvalidProgram)?,limits.string_bytes)?)
                    })
                } else { None };
                let next=pos.checked_add(1).ok_or(Error::ResourceLimit)?;
                // PHP assigns value before key (important if both destinations are the same).
                write(&mut heap,&mut slots,*value,v)?;
                if let (Some(dst),Some(k))=(key,k) {write(&mut heap,&mut slots,*dst,k)?;}
                write(&mut heap,&mut slots,*cursor,Value::Int(next))?;
            },
            Instruction::Jump { target } => { pc = *target; continue; },
            Instruction::JumpIfFalse { src, target } => { if !truth(read_value!(*src)?)? { pc = *target; continue; } },
            Instruction::TryRegion { .. } | Instruction::FinallyRegion { .. } => {},
            Instruction::Leave { target, cleanup } => {
                route_exit!('dispatch, Action::Jump { target: *target, cleanup }, pc);
            },
            Instruction::FinallyEnd { region } => {
                let Some(Instruction::FinallyRegion { handler_cleanup, .. }) = program.get(*region)
                else { return Err(Error::InvalidProgram); };
                let action = unwind::resume(*region, stack.len(), &mut suspended)?;
                exceptions::charge(&mut exception_remaining, handler_cleanup.len())?;
                for &slot in handler_cleanup {
                    replace_binding(&mut heap, &mut slots, &mut bindings, slot, Value::Undefined, false)?;
                }
                route_exit!('dispatch, action, *region);
            },
            Instruction::UnhandledMatch => return Err(Error::UnhandledMatch),
            Instruction::MatchFailure { subject } => {
                let value = read_value!(*subject)?;
                if !has_handlers && !php_fatal { return Err(Error::UnhandledMatch); }
                let message = trace::match_message(value, Some(&heap), source.map(|s| s.layout), classes)?;
                route_exception!('dispatch, Raised::Described { class: ThrowableClass::UnhandledMatchError, terminal: Error::UnhandledMatch, message, trace: None }, None);
            },
            Instruction::VerifyParameter { slot, name, variadic, .. }
            | Instruction::VerifyGeneralParameter { slot, name, variadic, .. } => {
                let (contract, by_ref) = match instr {
                    Instruction::VerifyParameter { contract, by_ref, .. } => (parameters::Contract::Scalar(*contract), *by_ref),
                    Instruction::VerifyGeneralParameter { contract, .. } => (parameters::Contract::General(contract), false),
                    _ => return Err(Error::InvalidProgram),
                };
                let source = source.ok_or(Error::InvalidProgram)?;
                let body = trace_body.ok_or(Error::InvalidProgram)?;
                let entry_count = if *variadic {
                    if active_method || !source.layout.bodies.get(body).is_some_and(|body| body.variadic) {
                        return Err(Error::InvalidProgram);
                    }
                    let Some(Value::Array(rest)) = slots.get(*slot) else { return Err(Error::InvalidProgram); };
                    if rest.len() > MAX_ARGS { return Err(Error::ArgumentCount); }
                    rest.len()
                } else { 1 };
                let mut positional = 0usize;
                for index in 0..entry_count {
                    let input = slots.get(*slot).ok_or(Error::InvalidSlot)?;
                    let (key, input) = if *variadic {
                        let Value::Array(rest) = input else { return Err(Error::InvalidProgram); };
                        let (key, value) = rest.entry(index).ok_or(Error::InvalidProgram)?;
                        (Some(key), value)
                    } else if by_ref {
                        if !matches!(input, Value::Reference(_)) { return Err(Error::ReferenceArgument); }
                        (None, heap.dereference(input)?)
                    } else { (None, input) };
                    if matches!(input, Value::Reference(_) | Value::Undefined) { return Err(Error::InvalidProgram); }
                    if active_method && matches!(contract, parameters::Contract::General(_)) && !compound_value(input) {
                        return Err(Error::UnsupportedValue);
                    }
                    let context = return_types::Context { heap: &heap, source, classes, ancestors: &ancestors, body, pc };
                    if !contract.matches_exactly(input, &context, &mut cast_remaining)? {
                        let Some(value) = contract.verify(input, &context, limits.string_bytes, &mut cast_remaining,
                            &mut trace_remaining, output, output_limit)? else {
                            let terminal = Error::UncaughtThrown(ThrowableClass::TypeError);
                            if !has_handlers && !php_fatal { return Err(terminal); }
                            let caller = stack.last().ok_or(Error::InvalidProgram)?;
                            let call_pc = caller.resume.checked_sub(1).ok_or(Error::InvalidProgram)?;
                            let call_line = trace::site(source.layout, caller.trace_body, call_pc).map_or(0, |site| site.line);
                            let argument = slot + usize::from(!active_method) + positional;
                            let message = trace::parameter_type_message(
                                source, body, argument, (!*variadic).then_some(name.as_bytes()), contract.name(),
                                input, call_line, &heap, classes, limits.string_bytes, &mut trace_remaining,
                            )?;
                            let mut diagnostic = trace::capture(source, trace::Active { body: trace_body, pc, slots: &slots },
                                &stack, &heap, None, &mut trace_remaining)?;
                            diagnostic.argument_type_failure = true;
                            route_exit!('dispatch, Action::Raise(Raised::Described {
                                class: ThrowableClass::TypeError, terminal, message, trace: Some(diagnostic),
                            }), pc);
                        };
                        if let Some(key) = &key {
                            let Some(Value::Array(rest)) = slots.get_mut(*slot) else { return Err(Error::InvalidProgram); };
                            rest.set(key.clone(), value).map_err(|(error, _)| Error::Data(error))?;
                        } else {
                            // In a reference frame entry this writes the cell already
                            // shared with the caller and leaves the binding intact.
                            write(&mut heap, &mut slots, *slot, value)?;
                        }
                    }
                    if key.as_ref().is_some_and(|key| key.as_int().is_some()) { positional += 1; }
                }
            },
            Instruction::VerifyReturn { src, dst } => {
                let context = return_types::Context {
                    heap: &heap, source: source.ok_or(Error::InvalidProgram)?, classes,
                    ancestors: &ancestors, body: trace_body.ok_or(Error::InvalidProgram)?, pc,
                };
                if let Some(message) = return_types::execute(
                    *src, *dst, &mut slots, context, limits.string_bytes, &mut cast_remaining,
                    &mut trace_remaining, output, output_limit,
                )? {
                    route_exception!('dispatch, Raised::Described {
                        class: ThrowableClass::TypeError,
                        terminal: Error::UncaughtThrown(ThrowableClass::TypeError),
                        message, trace: None,
                    }, None);
                }
            },
            Instruction::Terminate {src}=>{
                let mut status=0;
                // Request termination bypasses catches, callers and finally.
                // The host owns process exit and flushes output first.
                match read_value!(*src)? {
                    Value::Int(0)=>{},
                    Value::Int(code)=>status=*code as i32,
                    Value::Bytes(bytes)=>append_output(output,bytes.as_bytes(),output_limit)?,
                    value if !source.is_some_and(|s|s.layout.strict_types) && scalar(value)=>{
                        let code=match value {
                            Value::Bool(b)=>i32::from(*b),
                            Value::Float(x) if (i64::MIN as f64..-(i64::MIN as f64)).contains(x)=>{
                                if x.fract()!=0.0 {
                                    if let Some(source)=warning_source {
                                        diagnostics::Context{source,body:trace_body,pc}.integer_precision_loss(value,*x,output,output_limit)?;
                                    }
                                }
                                *x as i32
                            }
                            Value::Null=>{
                                if let Some(source)=warning_source {
                                    diagnostics::Context{source,body:trace_body,pc}.null_builtin_argument(b"exit",b"1",b"status",b"string|int",output,output_limit)?;
                                }
                                0
                            }
                            _=>return Err(Error::UnsupportedOperands),
                        };
                        status=code;
                    }
                    value=>{
                        let actual=match value {Value::Array(_)=>b"array".as_slice(),Value::Null=>b"null",Value::Bool(_)=>b"bool",Value::Float(_)=>b"float",Value::Object(id)=>trace::object_name(&heap,*id,source.map(|s|s.layout),classes)?,_=>return Err(Error::UnsupportedOperands)};
                        let message=ByteString::from_slices(&[b"exit(): Argument #1 ($status) must be of type string|int, ",actual,b" given"],limits.string_bytes,limits.string_bytes)?;
                        route_exception!('dispatch,Raised::Described{class:ThrowableClass::TypeError,terminal:Error::UncaughtThrown(ThrowableClass::TypeError),message,trace:None},Some((b"exit".as_slice(),&[value])));
                    }
                }
                if let Some(start)=request.start {
                    suspended.clear();
                    while let Some(frame)=stack.pop(){
                        release_frame_bindings(&mut heap,&slots,bindings,element_domain)?;
                        active_slots=active_slots.checked_sub(slots.len()).ok_or(Error::InvalidProgram)?;
                        frame_storage.recycle(std::mem::replace(&mut slots,frame.slots));
                        bindings=frame.bindings;
                        program=frame.code;
                    }
                    active_method=false;
                    active_finally=false;
                    active_closure=None;
                    trace_body=None;
                    request.status=status;
                    pc=if request.shutdown{start+1}else{start};

                    continue
                }
                if status!=0{return Err(Error::ExitStatus(status))}
                return Ok(Value::Null)
            }
            Instruction::Return { src } => {
                // A direct flat return moves its owner. A root reference is
                // read by value before the frame releases its last binding.
                // No heap collection or COW mutation while ownership transfers.
                let result = if element_domain && !stack.is_empty() && matches!(slots.get(*src),Some(Value::Array(_))) {
                    std::mem::replace(slots.get_mut(*src).ok_or(Error::InvalidSlot)?,Value::Undefined)
                }else{read_value!(*src)?.share()};
                if active_finally {
                    route_exit!('dispatch, Action::Return(result), pc);
                }
                complete_return!('dispatch, result);
            },
            Instruction::IntDiv { dst, left, right } => {
                let left = read_value!(*left)?;
                let right = read_value!(*right)?;
                string_operation_work::numeric_pair(left, right, &mut string_operation_remaining)?;
                let dividend = integer_coercion::parameter(left, limits.string_bytes)?;
                let divisor = integer_coercion::parameter(right, limits.string_bytes)?;
                let Some(quotient) = dividend.checked_div(divisor) else {
                    let (fault, terminal) = if divisor == 0 {
                        (ArithmeticFault::DivisionByZero, Error::DivisionByZero)
                    } else {
                        (ArithmeticFault::IntegerDivisionOverflow, Error::IntegerDivisionOverflow)
                    };
                    route_exception!('dispatch, Raised::Implicit { fault: ImplicitThrowable::Arithmetic(fault), terminal, trace: None },
                        Some((b"intdiv".as_slice(), &[left, right])));
                };
                write(&mut heap, &mut slots, *dst, Value::Int(quotient))?;
            },
            Instruction::ParentClass{dst,src,handled}=>{
                let context=source.ok_or(Error::InvalidProgram)?;
                let tag=if let Some(src)=src {
                    let value=read_value!(*src)?;
                    let tag=match value {
                        Value::Object(id)=>Some(heap.object_class(*id)?),
                        Value::Bytes(name)=>{
                            let key=name.as_bytes().strip_prefix(b"\\").unwrap_or(name.as_bytes());
                            heap.charge_class_work(key.len().checked_add((1+MAX_CLASS_NAME)*classes.len()).ok_or(Error::ResourceLimit)?)?;
                            if [b"stdClass".as_slice(),b"Closure",b"Generator",b"Throwable",b"Traversable",b"Iterator",
                                b"IteratorAggregate",b"ArrayAccess",b"Countable",b"Stringable",b"UnitEnum",b"BackedEnum",b"Fiber"]
                                .iter().any(|name|name.eq_ignore_ascii_case(key)) {Some(0)}
                            else if let Some(kind)=ThrowableClass::named(key){Some(kind.class_tag())}
                            else{classes.iter().position(|c|c.name.as_bytes().eq_ignore_ascii_case(key)).map(|owner|owner as u16+1)}
                        }
                        _=>None,
                    };
                    if let Some(tag)=tag {tag}
                    else {
                        let actual=if matches!(value,Value::Bool(_)){b"bool".as_slice()}else{diagnostics::Context::receiver_name(value)?};
                        let message=ByteString::from_slices(&[b"get_parent_class(): Argument #1 ($object_or_class) must be an object or a valid class name, ",
                            actual,b" given"],limits.string_bytes,limits.string_bytes)?;
                        let class=ThrowableClass::TypeError;
                        route_exception!('dispatch,Raised::Described{class,terminal:Error::UncaughtThrown(class),message,trace:None},None);
                    }
                } else {
                    if !handled && warning_source.is_some_and(|s|s.settings.is_some_and(|ini|ini.displays(crate::ini::Settings::E_DEPRECATED))){
                        let line=trace::site(context.layout,trace_body,pc).ok_or(Error::InvalidProgram)?.line;
                        diagnostics::render_at(output,output_limit,context.file,line,b"\nDeprecated: ",
                            &[b"Calling get_parent_class() without arguments is deprecated"])?;
                    }
                    current_scope!().map_or(0,|owner|owner as u16+1)
                };
                let parent=if let Some(kind)=ThrowableClass::from_tag(tag) {
                    kind.parent().map(|kind|kind.name().as_bytes())
                } else {
                    tag.checked_sub(1).and_then(|owner|parents.get(usize::from(owner))).copied().flatten()
                        .and_then(|owner|context.layout.classes.get(owner)).map(ByteString::as_bytes)
                };
                let value=if let Some(parent)=parent{Value::Bytes(ByteString::from_bytes(parent,limits.string_bytes)?)}
                    else{Value::Bool(false)};
                write(&mut heap,&mut slots,*dst,value)?;
            },
            Instruction::LexicalClass{dst,owner}=>{
                let context=source.ok_or(Error::InvalidProgram)?;
                if warning_source.is_some_and(|s|s.settings.is_some_and(|ini|ini.displays(crate::ini::Settings::E_DEPRECATED))){
                    let line=trace::site(context.layout,trace_body,pc).ok_or(Error::InvalidProgram)?.line;
                    diagnostics::render_at(output,output_limit,context.file,line,b"\nDeprecated: ",&[b"Calling get_class() without arguments is deprecated"])?;
                }
                let name=context.layout.classes.get(*owner).ok_or(Error::InvalidProgram)?.share();
                write(&mut heap,&mut slots,*dst,Value::Bytes(name))?;
            },
            Instruction::Relation{dst,src,rhs,strict,allow_string,dynamic}=>{
                let resolve=|value:&Value,object:bool,string:bool|->Result<Option<u16>,Error>{
                    match value{
                        Value::Object(id) if object=>Ok(Some(heap.object_class(*id)?)),
                        Value::Bytes(s) if string=>{
                            let key=s.as_bytes().strip_prefix(b"\\").unwrap_or(s.as_bytes());
                            heap.charge_class_work((1+MAX_CLASS_NAME)*classes.len())?;
                            if key.eq_ignore_ascii_case(b"stdClass"){return Ok(Some(0))}
                            if let Some(c)=ThrowableClass::named(key){return Ok(Some(c.class_tag()))}
                            Ok(classes.iter().position(|c|c.name.as_bytes().eq_ignore_ascii_case(key)).map(|i|i as u16+1))
                        }
                        _=>Ok(None)
                    }
                };
                let left=resolve(read_value!(*src)?,true,*allow_string)?;
                let right=read_value!(*rhs)?;
                let target=resolve(right,*dynamic,true)?;
                let ok=match (left,target){
                    (Some(a),Some(b)) if a==b=>!*strict,
                    (Some(a),Some(b)) if b>0 && usize::from(b)<=classes.len()=>accepts_receiver(usize::from(b)-1,a),
                    (Some(a),_)=>matches!(right,Value::Bytes(s) if ThrowableClass::from_tag(a).is_some_and(|c|CatchTypes::for_class(s.as_bytes()).matches(c))),
                    _=>false
                };
                write(&mut heap,&mut slots,*dst,Value::Bool(ok))?;
            },
            Instruction::CalledClass{dst}=>{
                let context=source.ok_or(Error::InvalidProgram)?;
                let scope=current_scope!();
                let Some(owner)=scope else{
                    let message=ByteString::from_slices(&[b"get_called_class() must be called from within a class"],limits.string_bytes,limits.string_bytes)?;
                    route_exception!('dispatch,Raised::Described{class:ThrowableClass::Error,terminal:Error::UncaughtThrown(ThrowableClass::Error),message,trace:None},None);
                };
                let called=if active_method{
                    let Value::Object(id)=read_value!(0)? else{return Err(Error::InvalidProgram);};
                    usize::from(heap.object_class(*id)?).checked_sub(1).ok_or(Error::InvalidProgram)?
                }else{
                    stack.last().and_then(|f|trace::site(context.layout,f.trace_body,f.resume.wrapping_sub(1))).and_then(|s|s.called_class).map_or(owner,usize::from)
                };
                let name=context.layout.classes.get(called).ok_or(Error::InvalidProgram)?.share();
                write(&mut heap,&mut slots,*dst,Value::Bytes(name))?;
            },
            Instruction::PrintTrace{dst,options,limit,table}=>{
                let flags=if let Some(s)=options{match read_value!(*s)?{
                    Value::Int(n)=>*n, Value::Bool(v) if !source.is_some_and(|s|s.layout.strict_types)=>i64::from(*v),_=>return Err(Error::UnsupportedOperands)
                }}else{i64::from(*table)};
                let count=if let Some(s)=limit{let Value::Int(n)=read_value!(*s)? else{return Err(Error::UnsupportedOperands)};*n}else{0};
                let cap=if count>0{count as usize}else{usize::MAX};
                if *table{
                    let result=trace_table::capture(source.ok_or(Error::InvalidProgram)?,trace::Active{body:trace_body,pc,slots:&slots},&stack,&heap,flags,cap,mode,limits.string_bytes,&mut trace_remaining)?;
                    write(&mut heap,&mut slots,*dst,result)?;
                    pc+=1;
                    continue
                }
                let trace=trace::capture_with_options(source.ok_or(Error::InvalidProgram)?,trace::Active{body:trace_body,pc,slots:&slots},&stack,&heap,None,&mut trace_remaining,Some((flags&2!=0,cap)))?;
                append_output(output,&trace.frames,output_limit)?;
                write(&mut heap,&mut slots,*dst,Value::Null)?;
            }
            Instruction::FrameArgs{dst,index,count}=>{
                let context=source.ok_or(Error::InvalidProgram)?;
                let Some(frame)=stack.last() else{
                    let text:&[u8]=if *count{b"func_num_args() must be called from a function context"}else if index.is_some(){b"func_get_arg() cannot be called from the global scope"}else{b"func_get_args() cannot be called from the global scope"};
                    let message=ByteString::from_slices(&[text],limits.string_bytes,limits.string_bytes)?;
                    route_exception!('dispatch,Raised::Described{class:ThrowableClass::Error,terminal:Error::UncaughtThrown(ThrowableClass::Error),message,trace:None},None);
                };
                let offset=usize::from(active_method);
                let body=context.layout.bodies.get(trace_body.ok_or(Error::InvalidProgram)?).ok_or(Error::InvalidProgram)?;
                let fixed=body.params.checked_sub(offset+usize::from(body.variadic)).ok_or(Error::InvalidProgram)?;
                let supplied=trace::site(context.layout,frame.trace_body,frame.resume.wrapping_sub(1)).map_or(frame.request_argc,|s|s.supplied).min(fixed);
                let mut args=empty_array(mode);
                for i in offset..offset+supplied{
                    let value=read_raw(&heap,&slots,i)?;
                    args.append(if matches!(value,Value::Undefined){Value::Null}else{value.share()}).map_err(|(e,_)|e)?;
                }
                if body.variadic {
                    let Value::Array(rest)=read_value!(offset+fixed)? else{return Err(Error::InvalidProgram)};
                    if rest.len()>MAX_ARGS{return Err(Error::ResourceLimit);}
                    for i in 0..rest.len(){
                        let (key,v)=rest.entry(i).ok_or(Error::InvalidProgram)?;
                        if key.as_int().is_some(){args.append(v.share()).map_err(|(e,_)|e)?;}
                    }
                }
                let result=if *count{Value::Int(args.len() as i64)}else if let Some(i)=index{
                    let Value::Int(i)=read_value!(*i)? else{return Err(Error::UnsupportedOperands)};
                    let Some(value)=args.get(&ArrayKey::int(*i)) else{
                        let reason:&[u8]=if *i<0{b"greater than or equal to 0"}else{b"less than the number of the arguments passed to the currently executed function"};
                        let message=ByteString::from_slices(&[b"func_get_arg(): Argument #1 ($position) must be ",reason],limits.string_bytes,limits.string_bytes)?;
                        route_exception!('dispatch,Raised::Described{class:ThrowableClass::ValueError,terminal:Error::UncaughtThrown(ThrowableClass::ValueError),message,trace:None},None);
                    };
                    value.share()
                }else{Value::Array(args)};
                write(&mut heap,&mut slots,*dst,result)?;
            },
            Instruction::AliasConflict{name,interface,line}=>{
                if show_warnings {
                    let context=source.ok_or(Error::InvalidProgram)?;
                    let at=trace::site(context.layout,trace_body,pc).ok_or(Error::InvalidProgram)?.line;
                    let kind:&[u8]=if *interface{b"interface "}else{b"class "};
                    let mut buf=[0u8;20];
                    diagnostics::render_at(output,output_limit,context.file,at,b"\nWarning: ",&[b"Cannot redeclare ",kind,name.as_bytes(),b" (previously declared in ",context.file,b":",integer_bytes(i64::from(*line),&mut buf),b")"])?;
                }
            },
            Instruction::Deprecation{message}=>{
                if let Some(context)=warning_source.filter(|s|s.settings.is_some_and(|ini|ini.displays(crate::ini::Settings::E_DEPRECATED))){
                    let caller=stack.last().ok_or(Error::InvalidProgram)?;
                    let at=caller.resume.wrapping_sub(1);
                    let line=if matches!(caller.code.get(at),Some(Instruction::RequestCall{..})){0}else{trace::site(context.layout,caller.trace_body,at).map_or(0,|s|s.line)};
                    diagnostics::render_at(output,output_limit,if line==0{b"Unknown"}else{context.file},line,b"\nDeprecated: ",&[message.as_bytes()])?;
                }
            },
            Instruction::Silence{begin}=>{
                if *begin{
                    suppression.enter(stack.len(),source,&mut warning_source,&mut show_warnings,limits.instructions)?;
                }else{
                    suppression.leave(stack.len(),&mut warning_source,&mut show_warnings)?;
                }
            },
            Instruction::SpreadCheck{array,key}=>{
                let Value::Array(a)=read_value!(*array)? else{return Err(Error::InvalidProgram)};
                let problem=match read_value!(*key)?{
                    Value::Int(_) if a.entry(a.len().wrapping_sub(1)).is_some_and(|(k,_)|k.as_bytes().is_some())=>
                        Some(ByteString::from_bytes(b"Cannot use positional argument after named argument during unpacking",limits.string_bytes)?),
                    Value::Bytes(name)=>{
                        string_operation_remaining=string_operation_remaining.checked_sub(name.len()+1).ok_or(Error::ResourceLimit)?;
                        if a.get(&ArrayKey::bytes(name.as_bytes())).is_some(){
                            Some(ByteString::from_slices(&[b"Named parameter $",name.as_bytes(),b" overwrites previous argument"],limits.string_bytes,limits.string_bytes)?)
                        }else{None}
                    }
                    Value::Int(_)=>None,
                    _=>return Err(Error::InvalidProgram)
                };
                if let Some(message)=problem{
                    let class=ThrowableClass::Error;
                    route_exception!('dispatch,Raised::Described{class,terminal:Error::UncaughtThrown(class),message,trace:None},None);
                }
            }
            Instruction::GcControl{dst,enable,ini}=>{
                let v=if *ini{
                    Value::Bytes(ByteString::from_bytes(if next_gc==usize::MAX{b"0"}else{b"1"},limits.string_bytes)?)
                }else if enable.is_some(){Value::Null}else{Value::Bool(next_gc!=usize::MAX)};
                if let Some(on)=enable{
                    if !on{next_gc=usize::MAX;}else if next_gc==usize::MAX{next_gc=GC_INTERVAL;}
                }
                write(&mut heap,&mut slots,*dst,v)?;
            }
            Instruction::Sequence{dst,op,args}=>{
                if args.is_empty() && matches!(op,Sequence::Diff|Sequence::Intersect){
                    let class=ThrowableClass::ArgumentCountError;
                    let name:&[u8]=if *op==Sequence::Diff{b"array_diff"}else{b"array_intersect"};
                    let message=ByteString::from_slices(&[name,b"() expects at least 1 argument, 0 given"],limits.string_bytes,limits.string_bytes)?;
                    route_exception!('dispatch,Raised::Described{class,terminal:Error::UncaughtThrown(class),message,trace:None},None);
                }
                if *op==Sequence::Substr && args.len()==1{
                    let class=ThrowableClass::ArgumentCountError;
                    let message=ByteString::from_bytes(b"substr() expects at least 2 arguments, 1 given",limits.string_bytes)?;
                    route_exception!('dispatch,Raised::Described{class,terminal:Error::UncaughtThrown(class),message,trace:None},None);
                }
                let mut values=Vec::new();
                crate::memory::reserve(&mut values,args.len(),MAX_ARGS)?;
                for &slot in args{values.push(read_value!(slot)?.share());}
                if matches!(op,Sequence::Slice|Sequence::Substr|Sequence::Splice){
                    let strict=source.is_some_and(|s|s.layout.strict_types);
                    for (i,arg) in values.iter_mut().enumerate().take(3).skip(1){
                        if matches!(arg,Value::Int(_)) || (i==2 && matches!(arg,Value::Null)){continue}
                        if !strict{
                            match arg{
                                Value::Float(v) if v.fract()==0.0 && *v>=i64::MIN as f64 && *v < -(i64::MIN as f64)=>{*arg=Value::Int(*v as i64);continue}
                                Value::Bool(v)=>{*arg=Value::Int(i64::from(*v));continue}
                                Value::Bytes(v)=>{string_operation_remaining=string_operation_remaining.checked_sub(v.len()+1).ok_or(Error::ResourceLimit)?;if let Ok(n)=std::str::from_utf8(v.as_bytes()).unwrap_or("").trim().parse::<i64>(){*arg=Value::Int(n);continue}},
                                _=>{}
                            }
                        }
                        let ty:&[u8]=match arg{Value::Null=>b"null",Value::Bytes(_)=>b"string",Value::Bool(_)=>b"bool",Value::Float(_)=>b"float",Value::Array(_)=>b"array",Value::Object(id)=>trace::object_name(&heap,*id,source.map(|s|s.layout),classes)?,_=>return Err(Error::UnsupportedOperands)};
                        let name:&[u8]=match op{Sequence::Slice=>b"array_slice",Sequence::Splice=>b"array_splice",_=>b"substr"};
                        let contract:&[u8]=if i==1{b"(): Argument #2 ($offset) must be of type int, "}else{b"(): Argument #3 ($length) must be of type ?int, "};
                        let message=ByteString::from_slices(&[name,contract,ty,b" given"],limits.string_bytes,limits.string_bytes)?;
                        let class=ThrowableClass::TypeError;
                        route_exception!('dispatch,Raised::Described{class,terminal:Error::UncaughtThrown(class),message,trace:None},None);
                    }
                }
                if let Some((name, kinds))=op.signature(){
                    let labels=op.parameter_names().ok_or(Error::InvalidProgram)?;
                    for (index,kind) in kinds.iter().copied().enumerate().take(values.len()){
                        let Some(kind)=kind else {continue};
                        let arg=&values[index];
                        if kind.exact(arg){continue}
                        let number=&[b'1'+index as u8];
                        let label=labels[index].ok_or(Error::InvalidProgram)?;
                        let expected=kind.name();
                        let context=warning_source.or(source).map(|source|return_types::Context {
                            heap:&heap,source,classes,ancestors:&ancestors,body:trace_body.unwrap_or(usize::MAX),pc,
                        });
                        let converted=if let (Some(context),Some(choices))=(&context,kind.coercion()){
                            if !context.source.layout.strict_types && matches!(arg,Value::Null){
                                diagnostics::Context{source:context.source,body:trace_body,pc}
                                    .null_builtin_argument(name,number,label,expected,output,output_limit)?;
                                Some(if choices.boolean {
                                    Value::Bool(false)
                                }else{
                                    scalar_cast::apply(if choices.int{CastKind::Int}else if choices.float{CastKind::Float}else{CastKind::String},
                                        arg,limits.string_bytes,&mut string_operation_remaining)?
                                })
                            }else if scalar(arg) {
                                return_types::coerce(arg,choices,context,limits.string_bytes,&mut string_operation_remaining,&mut trace_remaining,output,output_limit)?
                            }else{None}
                        }else{None};
                        if let Some(value)=converted { values[index]=value; continue; }
                        let actual=match arg {
                            Value::Null=>b"null".as_slice(),Value::Bytes(_)=>b"string",Value::Array(_)=>b"array",
                            Value::Int(_)=>b"int",Value::Bool(_)=>b"bool",Value::Float(_)=>b"float",
                            Value::Object(id)=>trace::object_name(&heap,*id,source.map(|s|s.layout),classes)?,
                            _=>return Err(Error::UnsupportedOperands)
                        };
                        let message=ByteString::from_slices(&[name,b"(): Argument #",number,b" ($",label,b") must be of type ",expected,b", ",actual,b" given"],limits.string_bytes,limits.string_bytes)?;
                        let class=ThrowableClass::TypeError;
                        route_exception!('dispatch,Raised::Described{class,terminal:Error::UncaughtThrown(class),message,trace:None},None);
                    }
                    if let Some(reason)=op.invalid_value(&values)?{
                        let message=ByteString::from_slices(&[name,reason],limits.string_bytes,limits.string_bytes)?;
                        let class=ThrowableClass::ValueError;
                        route_exception!('dispatch,Raised::Described{class,terminal:Error::UncaughtThrown(class),message,trace:None},None);
                    }
                }
                if *op == Sequence::IniQuantity {
                    let Some(Value::Bytes(input)) = values.first() else { return Err(Error::InvalidProgram) };
                    let quantity = ini_quantity::parse(input.as_bytes(), &mut string_operation_remaining)?;
                    if show_warnings {
                        if let Some(message) = quantity.warning(limits.string_bytes)? {
                            let source = warning_source.ok_or(Error::InvalidProgram)?;
                            diagnostics::Context { source, body: trace_body, pc }
                                .warning(output, output_limit, &[message.as_bytes()])?;
                        }
                    }
                    write(&mut heap, &mut slots, *dst, Value::Int(quantity.value))?;
                    pc += 1;
                    continue;
                }
                if matches!(op, Sequence::Minimum | Sequence::Maximum) {
                    let name = if *op == Sequence::Minimum { b"min".as_slice() } else { b"max".as_slice() };
                    let Some(Value::Array(args)) = values.first() else { return Err(Error::InvalidProgram) };
                    let problem = match args.len() {
                        0 => Some((ThrowableClass::ArgumentCountError,
                            ByteString::from_slices(&[name, b"() expects at least 1 argument, 0 given"], limits.string_bytes, limits.string_bytes)?)),
                        1 => {
                            let (_, arg) = args.entry(0).ok_or(Error::InvalidProgram)?;
                            let arg = heap.dereference(arg)?;
                            match arg {
                                Value::Array(arr) if arr.is_empty() => Some((ThrowableClass::ValueError,
                                    ByteString::from_slices(&[name, b"(): Argument #1 ($value) must contain at least one element"], limits.string_bytes, limits.string_bytes)?)),
                                Value::Array(_) => None,
                                other => {
                                    let actual = match other {
                                        Value::Null => b"null".as_slice(), Value::Bytes(_) => b"string", Value::Bool(_) => b"bool",
                                        Value::Int(_) => b"int", Value::Float(_) => b"float",
                                        Value::Object(id) => trace::object_name(&heap,*id,source.map(|s|s.layout),classes)?,
                                        _ => return Err(Error::InvalidProgram),
                                    };
                                    Some((ThrowableClass::TypeError,
                                        ByteString::from_slices(&[name, b"(): Argument #1 ($value) must be of type array, ", actual, b" given"], limits.string_bytes, limits.string_bytes)?))
                                }
                            }
                        }
                        _ => None,
                    };
                    if let Some((class, message)) = problem {
                        route_exception!('dispatch, Raised::Described {
                            class, terminal: Error::UncaughtThrown(class), message, trace: None,
                        }, None);
                    }
                }
                let (value,replacement)=sequence::apply(*op,&values,mode,limits.string_bytes,&mut string_operation_remaining,&heap)?;
                let value=if op.moves_cursor(){heap.dereference(&value)?.share()}else{value};
                if let Some(next)=replacement{write(&mut heap,&mut slots,args[0],next)?;}
                write(&mut heap,&mut slots,*dst,value)?;
            },
            Instruction::ErrorReporting{dst,src}=>{
                let level=match read_value!(*src)? {
                    Value::Int(n)=>Some(*n as i32),Value::Null=>None,
                    _=>return Err(Error::UnsupportedOperands)
                };
                let previous=warning_source.and_then(|s|s.settings).map_or(crate::ini::Settings::E_ALL,|s|s.error_reporting);
                if let Some(level)=level {
                    if warning_source.is_none() {
                        warning_source=source.map(|mut context|{context.settings=Some(crate::ini::Settings::displayed());context});
                    }
                    let settings=warning_source.as_mut().and_then(|s|s.settings.as_mut()).ok_or(Error::InvalidProgram)?;
                    settings.error_reporting=level;
                    show_warnings=settings.displays(crate::ini::Settings::E_WARNING);
                }
                write(&mut heap,&mut slots,*dst,Value::Int(i64::from(previous)))?;
            },
            Instruction::StringLength { dst, src } => {
                let value=read_value!(*src)?;
                let len=if matches!(value,Value::Null) && warning_source.is_some_and(|s|!s.layout.strict_types) {
                    let source=warning_source.ok_or(Error::UnsupportedOperands)?;
                    diagnostics::Context{source,body:trace_body,pc}.null_builtin_argument(b"strlen",b"1",b"string",b"string",output,output_limit)?;
                    0
                }else if source.is_some_and(|s|s.layout.strict_types) && !matches!(value,Value::Bytes(_)){
                    let actual=match value {Value::Array(_)=>b"array".as_slice(),Value::Null=>b"null",Value::Bool(_)=>b"bool",Value::Int(_)=>b"int",Value::Float(_)=>b"float",Value::Object(id)=>trace::object_name(&heap,*id,source.map(|s|s.layout),classes)?,_=>return Err(Error::UnsupportedOperands)};
                    let message=ByteString::from_slices(&[b"strlen(): Argument #1 ($string) must be of type string, ",actual,b" given"],limits.string_bytes,limits.string_bytes)?;
                    route_exception!('dispatch,Raised::Described{class:ThrowableClass::TypeError,terminal:Error::UncaughtThrown(ThrowableClass::TypeError),message,trace:None},Some((b"strlen".as_slice(),&[value])));
                }else{scalar_cast::string_length(value)?};
                write(&mut heap, &mut slots, *dst, Value::Int(len))?;
            },
            Instruction::StringRepeat { dst, src, times } => {
                let input = read_value!(*src)?;
                let count = read_value!(*times)?;
                let (Value::Bytes(bytes), Value::Int(count_value)) = (input, count) else {
                    return Err(Error::UnsupportedOperands);
                };
                if *count_value < 0 {
                    route_exception!('dispatch, Raised::Implicit {
                        fault: ImplicitThrowable::RepeatNegativeCount,
                        terminal: Error::UncaughtThrown(ThrowableClass::ValueError),
                        trace: None,
                    }, Some((b"str_repeat".as_slice(), &[input, count])));
                }
                let result = scalar_cast::repeat_bytes(bytes, *count_value, limits.string_bytes, &mut cast_remaining)?;
                write(&mut heap, &mut slots, *dst, Value::Bytes(result))?;
            },
            Instruction::Bin2Hex { dst, src } => {
                let input = read_value!(*src)?;
                let value = scalar_cast::binary_hex(input, limits.string_bytes, &mut cast_remaining)?;
                write(&mut heap, &mut slots, *dst, value)?;
            },
            Instruction::StringCompare { dst, left, right, length, ignore_case } => {
                let left = read_value!(*left)?;
                let right = read_value!(*right)?;
                let length = length.map(|slot| read_value!(slot)).transpose()?;
                let bound = if let Some(value) = length {
                    string_operation_work::unary(value, &mut string_operation_remaining)?;
                    Some(integer_coercion::parameter(value, limits.string_bytes)?)
                } else {
                    None
                };
                let result = scalar_cast::compare_strings(
                    left, right, bound, *ignore_case, limits.string_bytes, &mut cast_remaining,
                )?;
                let Some(result) = result else {
                    let length = length.ok_or(Error::InvalidProgram)?;
                    let name = if *ignore_case { b"strncasecmp".as_slice() } else { b"strncmp" };
                    route_exception!('dispatch, Raised::Implicit {
                        fault: ImplicitThrowable::NegativeStringComparisonLength { ignore_case: *ignore_case },
                        terminal: Error::UncaughtThrown(ThrowableClass::ValueError),
                        trace: None,
                    }, Some((name, &[left, right, length])));
                };
                write(&mut heap, &mut slots, *dst, Value::Int(result))?;
            },
            Instruction::Interpolate { dst, parts } => {
                let sources = parts.iter().map(|&slot| read_value!(slot));
                let value = scalar_cast::interpolate(sources, limits.string_bytes, &mut cast_remaining)?;
                write(&mut heap, &mut slots, *dst, value)?;
            },
            Instruction::PrintR { dst, src, return_flag } => {
                let value = read_value!(*src)?;
                let flag = return_flag.map(|slot| read_value!(slot)).transpose()?;
                if let Some(flag) = flag {
                    if !scalar(flag) {
                        let type_name: &[u8] = match flag {
                            Value::Array(_) => b"array",
                            Value::Object(id) => trace::object_name(&heap, *id, source.map(|s| s.layout), classes)?,
                            _ => return Err(Error::UnsupportedValue),
                        };
                        let message = var_dump::return_flag_error(type_name, limits.string_bytes, &mut cast_remaining)?;
                        route_exception!('dispatch, Raised::Described {
                            class: ThrowableClass::TypeError, terminal: Error::UncaughtThrown(ThrowableClass::TypeError),
                            message, trace: None,
                        }, Some((b"print_r".as_slice(), &[value, flag])));
                    }
                    if matches!(flag, Value::Null) {
                        if let Some(source) = source {
                            let context = diagnostics::Context { source, body: trace_body, pc };
                            context.null_builtin_argument(b"print_r", b"2", b"return", b"bool", output, output_limit)?;
                        }
                    }
                }
                let wants_return = flag.map(truth).transpose()?.unwrap_or(false);
                let result = var_dump::print_r(output, value, wants_return, output_limit, limits.string_bytes,
                    &heap, source, classes, &mut cast_remaining)?;
                write(&mut heap, &mut slots, *dst, result)?;
            },
            Instruction::VarDump { args } => {
                for &arg in args {
                    let value = read_value!(arg)?;
                    var_dump::append(output, value, output_limit, &heap, source, classes)?;
                }
            },
            Instruction::Emit { src } => {
                let v = read_value!(*src)?;
                match v {
                    Value::Bytes(s) => append_output(output, s.as_bytes(), output_limit)?,
                    Value::Int(n) => append_integer(output, *n, output_limit)?,
                    Value::Float(n) => append_float(output, *n, output_limit)?,
                    Value::Bool(true) => append_output(output, b"1", output_limit)?,
                    Value::Bool(false) | Value::Null => {},
                    Value::Object(id) if heap.closure_function(*id)?.is_some() => {
                        let message=ByteString::from_slices(&[b"Object of class Closure could not be converted to string"],limits.string_bytes,limits.string_bytes)?;
                        route_exception!('dispatch,Raised::Described{class:ThrowableClass::Error,terminal:Error::UncaughtThrown(ThrowableClass::Error),message,trace:None},None);
                    }
                    Value::Object(id) if heap.throwable(*id)?.is_some() => {
                        let bytes = trace::render(&heap, *id, file, false, output_limit, &mut trace_remaining)?;
                        append_output(output, &bytes, output_limit)?;
                    },
                    _ => return Err(Error::UnsupportedOperands),
                }
            },
        }
        pc = pc.checked_add(1).ok_or(Error::InvalidTarget)?;
    }
    Err(Error::StepLimit)
}

pub(crate) fn append_output(out: &mut Vec<u8>, bytes: &[u8], limit: usize) -> Result<(), Error> {
    crate::memory::reserve(out, bytes.len(), limit)?;
    out.extend_from_slice(bytes);
    Ok(())
}
pub(crate) fn append_integer(out: &mut Vec<u8>, value: i64, limit: usize) -> Result<(), Error> {
    // Fixed stack buffer: no temporary heap allocation for decimal formatting.
    let mut buf = [0u8; 20];
    append_output(out, integer_bytes(value, &mut buf), limit)
}

fn integer_bytes(value: i64, buf: &mut [u8; 20]) -> &[u8] {
    let mut i = buf.len();
    let mut n = value.unsigned_abs();
    loop {
        i -= 1; buf[i] = b'0' + (n % 10) as u8; n /= 10;
        if n == 0 { break; }
    }
    if value < 0 { i -= 1; buf[i] = b'-'; }
    &buf[i..]
}

#[inline(never)]
pub(crate) fn append_float(out: &mut Vec<u8>, value: f64, limit: usize) -> Result<(), Error> {
    let text = float_text::FloatText::new(value)?;
    append_output(out, text.bytes(), limit)
}

#[cfg(test)]
mod direct_binding_tests {
    use super::*;
    #[test]
    fn frame_binding_transitions_and_release() {
        let mut heap=Heap::new(16,4,128);
        let a=heap.reference_for(&Value::Int(1)).unwrap(); let b=heap.reference_for(&Value::Int(2)).unwrap();
        let mut caller=new_slots(4).unwrap(); let mut caller_count=0;
        replace_binding(&mut heap,&mut caller,&mut caller_count,0,Value::Reference(a),false).unwrap();
        replace_binding(&mut heap,&mut caller,&mut caller_count,1,Value::Reference(a),false).unwrap();
        replace_binding(&mut heap,&mut caller,&mut caller_count,1,Value::Reference(a),false).unwrap();
        let mut callee=new_slots(4).unwrap(); let mut callee_count=0;
        replace_binding(&mut heap,&mut callee,&mut callee_count,0,Value::Reference(a),false).unwrap();
        replace_binding(&mut heap,&mut callee,&mut callee_count,1,Value::Reference(a),false).unwrap();
        assert_eq!(heap.direct_reference_links(a).unwrap().registers(),4);
        write(&mut heap,&mut callee,0,Value::Int(7)).unwrap();
        assert_eq!(heap.direct_reference_links(a).unwrap().registers(),4);
        replace_binding(&mut heap,&mut callee,&mut callee_count,0,Value::Reference(b),false).unwrap();
        replace_binding(&mut heap,&mut callee,&mut callee_count,1,Value::Undefined,false).unwrap();
        assert_eq!((caller_count,callee_count),(2,1));
        assert_eq!(heap.direct_reference_links(a).unwrap().registers(),2);
        assert_eq!(heap.direct_reference_links(b).unwrap().registers(),1);
        release_frame_bindings(&mut heap,&callee,callee_count,false).unwrap(); drop(callee);
        assert_eq!(heap.direct_reference_links(b).unwrap().registers(),0);
        release_frame_bindings(&mut heap,&caller,caller_count,false).unwrap(); drop(caller);
        assert_eq!(heap.direct_reference_links(a).unwrap().registers(),0);
    }
    #[test]
    fn invalid_register_target_does_not_bind() {
        let mut heap=Heap::new(16,4,128); let a=heap.reference_for(&Value::Null).unwrap();
        let mut slots=new_slots(1).unwrap(); let mut bindings=0;
        assert_eq!(replace_binding(&mut heap,&mut slots,&mut bindings,1,Value::Reference(a),false),Err(Error::InvalidSlot));
        assert_eq!(bindings,0); assert_eq!(heap.direct_reference_links(a).unwrap().registers(),0);
    }
}
