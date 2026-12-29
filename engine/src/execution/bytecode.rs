use super::*;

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
    VerifyUnpackArray { src: usize, argument: bool },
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
