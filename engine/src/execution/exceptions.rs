//! Bounded immutable regions. Handlers are entered only by an exceptional transfer.
use super::{Error, Instruction};
use crate::{memory::reserve, Value};

pub(crate) const MAX_CATCHES: usize = 32;
const MAX_DEPTH: usize = 48;
pub(super) const MAX_CONTINUATIONS: usize = (super::MAX_CALL_DEPTH + 1) * MAX_DEPTH;
const MAX_METADATA: usize = 131_072;
pub(super) const TOTAL_WORK: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ArithmeticFault {
    DivisionByZero,
    ModuloByZero,
    IntegerDivisionOverflow,
    NegativeShift,
}

impl ArithmeticFault {
    pub(crate) fn from_error(error: Error) -> Option<Self> {
        match error {
            Error::DivisionByZero => Some(Self::DivisionByZero),
            Error::ModuloByZero => Some(Self::ModuloByZero),
            Error::IntegerDivisionOverflow => Some(Self::IntegerDivisionOverflow),
            Error::NegativeShift => Some(Self::NegativeShift),
            _ => None,
        }
    }

    pub(crate) fn class(self) -> ThrowableClass {
        match self {
            Self::DivisionByZero | Self::ModuloByZero => ThrowableClass::DivisionByZeroError,
            Self::IntegerDivisionOverflow | Self::NegativeShift => ThrowableClass::ArithmeticError,
        }
    }

    pub(crate) fn message(self) -> &'static str {
        match self {
            Self::DivisionByZero => "Division by zero",
            Self::ModuloByZero => "Modulo by zero",
            Self::IntegerDivisionOverflow => "Division of PHP_INT_MIN by -1 is not an integer",
            Self::NegativeShift => "Bit shift by negative number",
        }
    }

}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ThrowableClass {
    Exception,
    Error,
    ArithmeticError,
    DivisionByZeroError,
    TypeError,
    UnhandledMatchError,
    ValueError,
    ErrorException,
    CompileError,
    ParseError,
    ArgumentCountError,
    AssertionError,
    LogicException,
    RuntimeException,
    BadFunctionCallException,
    BadMethodCallException,
    DomainException,
    InvalidArgumentException,
    LengthException,
    OutOfRangeException,
    OutOfBoundsException,
    OverflowException,
    RangeException,
    UnderflowException,
    UnexpectedValueException,
    ReflectionException,
    FiberError,
    RandomException,
}

impl ThrowableClass {
    pub(super) const BUILTINS: [Self; 28] = [
        Self::Exception,
        Self::Error,
        Self::ArithmeticError,
        Self::DivisionByZeroError,
        Self::TypeError,
        Self::UnhandledMatchError,
        Self::ValueError,
        Self::ErrorException,
        Self::CompileError,
        Self::ParseError,
        Self::ArgumentCountError,
        Self::AssertionError,
        Self::LogicException,
        Self::RuntimeException,
        Self::BadFunctionCallException,
        Self::BadMethodCallException,
        Self::DomainException,
        Self::InvalidArgumentException,
        Self::LengthException,
        Self::OutOfRangeException,
        Self::OutOfBoundsException,
        Self::OverflowException,
        Self::RangeException,
        Self::UnderflowException,
        Self::UnexpectedValueException,
        Self::ReflectionException,
        Self::FiberError,
        Self::RandomException,
    ];

    pub(crate) fn named(name: &[u8]) -> Option<Self> {
        Self::BUILTINS.into_iter().find(|class| name.eq_ignore_ascii_case(class.name().as_bytes()))
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Exception => "Exception",
            Self::Error => "Error",
            Self::ArithmeticError => "ArithmeticError",
            Self::DivisionByZeroError => "DivisionByZeroError",
            Self::TypeError => "TypeError",
            Self::UnhandledMatchError => "UnhandledMatchError",
            Self::ValueError => "ValueError",
            Self::ErrorException => "ErrorException",
            Self::CompileError => "CompileError",
            Self::ParseError => "ParseError",
            Self::ArgumentCountError => "ArgumentCountError",
            Self::AssertionError => "AssertionError",
            Self::LogicException => "LogicException",
            Self::RuntimeException => "RuntimeException",
            Self::BadFunctionCallException => "BadFunctionCallException",
            Self::BadMethodCallException => "BadMethodCallException",
            Self::DomainException => "DomainException",
            Self::InvalidArgumentException => "InvalidArgumentException",
            Self::LengthException => "LengthException",
            Self::OutOfRangeException => "OutOfRangeException",
            Self::OutOfBoundsException => "OutOfBoundsException",
            Self::OverflowException => "OverflowException",
            Self::RangeException => "RangeException",
            Self::UnderflowException => "UnderflowException",
            Self::UnexpectedValueException => "UnexpectedValueException",
            Self::ReflectionException => "ReflectionException",
            Self::FiberError => "FiberError",
            Self::RandomException => "Random\\RandomException",
        }
    }

    pub(super) fn parent(self) -> Option<Self> {
        match self {
            Self::Exception | Self::Error => None,
            Self::ArithmeticError | Self::TypeError | Self::UnhandledMatchError | Self::ValueError | Self::CompileError | Self::AssertionError | Self::FiberError => Some(Self::Error),
            Self::DivisionByZeroError => Some(Self::ArithmeticError),
            Self::ErrorException | Self::LogicException | Self::RuntimeException | Self::ReflectionException | Self::RandomException => Some(Self::Exception),
            Self::ParseError => Some(Self::CompileError),
            Self::ArgumentCountError => Some(Self::TypeError),
            Self::BadFunctionCallException | Self::DomainException | Self::InvalidArgumentException | Self::LengthException | Self::OutOfRangeException => Some(Self::LogicException),
            Self::BadMethodCallException => Some(Self::BadFunctionCallException),
            Self::OutOfBoundsException | Self::OverflowException | Self::RangeException | Self::UnderflowException | Self::UnexpectedValueException => Some(Self::RuntimeException),
        }
    }

    pub(crate) fn class_tag(self) -> u16 {
        // Reserve tags starting at the high end; module classes grow from 1.
        u16::MAX - self as u16
    }

    pub(super) fn from_tag(tag: u16) -> Option<Self> {
        Self::BUILTINS.get(usize::from(u16::MAX - tag)).copied()
    }

    pub(crate) fn is_exception_tag(tag: u16) -> bool {
        tag > u16::MAX - Self::BUILTINS.len() as u16
    }

    const fn bit(self) -> u32 {
        1 << self as u8
    }
}

/// A union of built-in Throwable classes accepted by a catch clause.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CatchTypes(u32);

impl CatchTypes {
    pub const DIVISION_BY_ZERO: Self = Self(ThrowableClass::DivisionByZeroError.bit());
    pub const ARITHMETIC: Self = Self(ThrowableClass::ArithmeticError.bit() | Self::DIVISION_BY_ZERO.0);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub(crate) fn for_class(name: &[u8]) -> Self {
        if name.eq_ignore_ascii_case(b"Throwable") {
            return Self((1u32 << ThrowableClass::BUILTINS.len())-1);
        }
        let Some(base) = ThrowableClass::named(name) else {return Self::default()};
        // Resolve the inheritance closure once per catch clause. Dispatch
        // remains one bit test, including for a union of several classes.
        let mut bits=base.bit();
        for class in ThrowableClass::BUILTINS {
            let mut cursor=class.parent();
            while let Some(parent)=cursor {
                if parent==base { bits|=class.bit();break; }
                cursor=parent.parent();
            }
        }
        Self(bits)
    }

    pub(super) fn matches(self, class: ThrowableClass) -> bool {
        self.0 & class.bit() != 0
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum ImplicitThrowable {
    Arithmetic(ArithmeticFault),
    NonObject,
    NonThrowable,
    StringAppend,
    ArrayAppendOccupied,
    CannotCallConstructor,
    MethodNameNotString,
    RangeZeroStep,
    RangeNegativeIncreasingStep,
    RangeStepExceedsSpan,
    RepeatNegativeCount,
    NegativeStringComparisonLength { ignore_case: bool },
    GetClassArgument(NonObjectType),
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum NonObjectType { Null, Bool, Int, Float, String, Array }

impl NonObjectType {
    pub(super) fn of(value: &Value) -> Result<Self, Error> {
        Ok(match value {
            Value::Null => Self::Null,
            Value::Bool(_) => Self::Bool,
            Value::Int(_) => Self::Int,
            Value::Float(_) => Self::Float,
            Value::Bytes(_) => Self::String,
            Value::Array(_) => Self::Array,
            _ => return Err(Error::InvalidProgram),
        })
    }
}

impl ImplicitThrowable {
    pub(crate) fn class(self) -> ThrowableClass {
        match self {
            Self::Arithmetic(fault) => fault.class(),
            Self::GetClassArgument(_) => ThrowableClass::TypeError,
            Self::RangeZeroStep | Self::RangeNegativeIncreasingStep | Self::RangeStepExceedsSpan
            | Self::RepeatNegativeCount | Self::NegativeStringComparisonLength { .. } => ThrowableClass::ValueError,
            Self::NonObject | Self::NonThrowable | Self::StringAppend | Self::ArrayAppendOccupied | Self::CannotCallConstructor | Self::MethodNameNotString => ThrowableClass::Error,
        }
    }

    pub(crate) fn message(self) -> &'static [u8] {
        match self {
            Self::Arithmetic(fault) => fault.message().as_bytes(),
            Self::GetClassArgument(NonObjectType::Null) =>
                b"get_class(): Argument #1 ($object) must be of type object, null given",
            Self::GetClassArgument(NonObjectType::Bool) =>
                b"get_class(): Argument #1 ($object) must be of type object, bool given",
            Self::GetClassArgument(NonObjectType::Int) =>
                b"get_class(): Argument #1 ($object) must be of type object, int given",
            Self::GetClassArgument(NonObjectType::Float) =>
                b"get_class(): Argument #1 ($object) must be of type object, float given",
            Self::GetClassArgument(NonObjectType::String) =>
                b"get_class(): Argument #1 ($object) must be of type object, string given",
            Self::GetClassArgument(NonObjectType::Array) =>
                b"get_class(): Argument #1 ($object) must be of type object, array given",
            Self::NonObject => b"Can only throw objects",
            Self::NonThrowable => b"Cannot throw objects that do not implement Throwable",
            Self::StringAppend => b"[] operator not supported for strings",
            Self::ArrayAppendOccupied => b"Cannot add element to the array as the next element is already occupied",
            Self::CannotCallConstructor => b"Cannot call constructor",
            Self::MethodNameNotString => b"Method name must be a string",
            Self::RangeZeroStep => b"range(): Argument #3 ($step) cannot be 0",
            Self::RangeNegativeIncreasingStep => b"range(): Argument #3 ($step) must be greater than 0 for increasing ranges",
            Self::RangeStepExceedsSpan => b"range(): Argument #3 ($step) must be less than the range spanned by argument #1 ($start) and argument #2 ($end)",
            Self::RepeatNegativeCount => b"str_repeat(): Argument #2 ($times) must be greater than or equal to 0",
            Self::NegativeStringComparisonLength { ignore_case: true } =>
                b"strncasecmp(): Argument #3 ($length) must be greater than or equal to 0",
            Self::NegativeStringComparisonLength { ignore_case: false } =>
                b"strncmp(): Argument #3 ($length) must be greater than or equal to 0",
        }
    }
}

#[derive(Debug)]
pub struct CatchClause {
    pub types: CatchTypes,
    pub target: usize,
    pub binding: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ScopeKind { Ordinary, FinallyProtected, FinallyBody }

#[derive(Clone, Copy)]
struct Scope {
    end: usize,
    parent: Option<usize>,
    kind: ScopeKind,
}

pub(super) fn charge(remaining: &mut usize, work: usize) -> Result<(), Error> {
    *remaining = remaining.checked_sub(work).ok_or(Error::ResourceLimit)?;
    Ok(())
}

fn add_scope(scopes: &mut [Option<Scope>], start: usize, end: usize, kind: ScopeKind) -> Result<(), Error> {
    let entry = scopes.get_mut(start).ok_or(Error::InvalidTarget)?;
    if entry.is_some() || start >= end {
        return Err(Error::InvalidProgram);
    }
    *entry = Some(Scope { end, parent: None, kind });
    Ok(())
}

fn closure_jump(program: &[Instruction], pc: usize, after: usize) -> Result<(), Error> {
    if matches!(program.get(pc), Some(Instruction::Jump { target }) if *target == after) {
        Ok(())
    } else {
        Err(Error::InvalidProgram)
    }
}

fn validate_cleanup(cleanup: &[usize], slots: usize, metadata: &mut usize) -> Result<(), Error> {
    if cleanup.len() > slots { return Err(Error::ResourceLimit); }
    charge(metadata, cleanup.len())?;
    if cleanup.iter().any(|slot| *slot >= slots) {
        return Err(Error::InvalidSlot);
    }
    if cleanup.windows(2).any(|pair| pair[0] >= pair[1]) {
        return Err(Error::InvalidProgram);
    }
    Ok(())
}

/// Check private catch entries and properly nested scopes, including dead code.
#[cold]
pub(super) fn validate(program: &[Instruction], slots: usize) -> Result<(), Error> {
    use Instruction as I;
    let mut starts = Vec::new();
    reserve(&mut starts, program.len(), program.len())?;
    starts.resize(program.len(), None);
    let mut metadata = MAX_METADATA;
    for (pc, instruction) in program.iter().enumerate() {
        match instruction {
            I::FinallyRegion { entry, finish, protected_cleanup, handler_cleanup } => {
                if !(pc + 1 < *entry && *entry <= *finish && *finish < program.len() - 1) {
                    return Err(Error::InvalidTarget);
                }
                if !matches!(program[*entry - 1], I::Leave { target, .. } if target == *finish + 1) {
                    return Err(Error::InvalidProgram);
                }
                if !matches!(program[*finish], I::FinallyEnd { region } if region == pc) {
                    return Err(Error::InvalidProgram);
                }
                validate_cleanup(protected_cleanup, slots, &mut metadata)?;
                validate_cleanup(handler_cleanup, slots, &mut metadata)?;
                add_scope(&mut starts, pc + 1, *entry, ScopeKind::FinallyProtected)?;
                add_scope(&mut starts, *entry, *finish + 1, ScopeKind::FinallyBody)?;
            }
            I::FinallyEnd { region } => {
                if !matches!(program.get(*region), Some(I::FinallyRegion { finish, .. }) if *finish == pc) {
                    return Err(Error::InvalidProgram);
                }
            }
            I::Leave { cleanup, .. } => validate_cleanup(cleanup, slots, &mut metadata)?,
            _ => {}
        }
        let I::TryRegion { protected_end, after, catches, cleanup } = instruction else { continue };
        let (&end, &after) = (protected_end, after);
        if !(pc < end && end < after && after < program.len()) {
            return Err(Error::InvalidTarget);
        }
        if catches.is_empty() || catches[0].target != end + 1 {
            return Err(Error::InvalidProgram);
        }
        if catches.len() > MAX_CATCHES { return Err(Error::ResourceLimit); }
        charge(&mut metadata, catches.len())?;
        validate_cleanup(cleanup, slots, &mut metadata)?;
        closure_jump(program, end, after)?;
        add_scope(&mut starts, pc + 1, end + 1, ScopeKind::Ordinary)?;
        for (i, catch) in catches.iter().enumerate() {
            if catch.binding.is_some_and(|slot| slot >= slots) {
                return Err(Error::InvalidSlot);
            }
            if catch.binding.is_some_and(|slot| cleanup.binary_search(&slot).is_ok()) {
                return Err(Error::InvalidProgram);
            }
            let next = catches.get(i + 1).map_or(after, |next| next.target);
            if catch.target <= end || catch.target >= next || next > after {
                return Err(Error::InvalidTarget);
            }
            closure_jump(program, next - 1, after)?;
            add_scope(&mut starts, catch.target, next, ScopeKind::Ordinary)?;
        }
    }

    let mut scope_at = Vec::new();
    reserve(&mut scope_at, program.len(), program.len())?;
    let mut active: Option<usize> = None;
    let mut depth = 0;
    for (pc, instruction) in program.iter().enumerate() {
        // Multiple adjacent scopes can close at the same boundary.
        while let Some(id) = active {
            let scope = starts[id].ok_or(Error::InvalidProgram)?;
            if pc < scope.end { break; }
            active = scope.parent;
            depth -= 1;
        }
        if let Some(mut scope) = starts[pc] {
            if active.is_some_and(|id| starts[id].is_some_and(|parent| scope.end > parent.end)) {
                return Err(Error::InvalidProgram);
            }
            if depth == MAX_DEPTH { return Err(Error::ResourceLimit); }
            depth += 1;
            scope.parent = active;
            starts[pc] = Some(scope);
            active = Some(pc);
        }
        let after = match instruction {
            I::TryRegion { after, .. } => Some(*after),
            I::FinallyRegion { finish, .. } => Some(*finish + 1),
            _ => None,
        };
        if let (Some(after), Some(id)) = (after, active) {
            if after >= starts[id].ok_or(Error::InvalidProgram)?.end {
                return Err(Error::InvalidProgram);
            }
        }
        scope_at.push(active);
    }
    for (pc, instruction) in program.iter().enumerate() {
        let target = match instruction {
            I::Jump { target } | I::Leave { target, .. } | I::JumpIfFalse { target, .. }
            | I::ForeachNext { end: target, .. }
            | I::ForeachRefNext { end: target, .. }
            | I::ForeachValueNext { end: target, .. } => *target,
            _ => continue,
        };
        let destination = scope_at[target];
        let mut source = scope_at[pc];
        let mut exits_finally_protected = false;
        while source != destination {
            let id = source.ok_or(Error::InvalidTarget)?;
            let scope = starts[id].ok_or(Error::InvalidProgram)?;
            match scope.kind {
                ScopeKind::Ordinary => {},
                ScopeKind::FinallyProtected => exits_finally_protected = true,
                ScopeKind::FinallyBody => return Err(Error::InvalidTarget),
            }
            source = scope.parent;
        }
        if exits_finally_protected != matches!(instruction, I::Leave { .. }) {
            return Err(Error::InvalidTarget);
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub(super) enum ExitKind { Jump(usize), Return, Raise(ThrowableClass) }

pub(super) enum ExitEvent<'a> {
    Catch { clause: &'a CatchClause, cleanup: &'a [usize] },
    Enter { region: usize, entry: usize, cleanup: &'a [usize] },
    Override { region: usize, cleanup: &'a [usize] },
}

/// Reverse marker order is innermost first for verified lexical regions.
/// Resume scanning before a handler whose pending exit has been replaced.
#[cold]
pub(super) fn exit_event<'a>(
    program: &'a [Instruction], pc: usize, before: usize, kind: ExitKind, work: &mut usize,
) -> Result<Option<ExitEvent<'a>>, Error> {
    let prefix = program.get(..before).ok_or(Error::InvalidTarget)?;
    for (region, instruction) in prefix.iter().enumerate().rev() {
        charge(work, 1)?;
        match (instruction, kind) {
            (Instruction::TryRegion { protected_end, catches, cleanup, .. }, ExitKind::Raise(class))
                if pc < *protected_end =>
            {
                for clause in catches {
                    charge(work, 1)?;
                    if clause.types.matches(class) {
                        return Ok(Some(ExitEvent::Catch { clause, cleanup }));
                    }
                }
            }
            (Instruction::FinallyRegion { entry, finish, protected_cleanup, handler_cleanup }, kind) => {
                if pc < *entry {
                    if let ExitKind::Jump(target) = kind {
                        if region < target && target < *entry { continue; }
                    }
                    return Ok(Some(ExitEvent::Enter { region, entry: *entry, cleanup: protected_cleanup }));
                }
                if pc <= *finish && !matches!(kind, ExitKind::Jump(_)) {
                    return Ok(Some(ExitEvent::Override { region, cleanup: handler_cleanup }));
                }
            }
            _ => {}
        }
    }
    Ok(None)
}
