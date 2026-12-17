//! Frame-local exits and bounded suspension while a finally body executes.
use super::{
    collect_at_pressure, release_frame_bindings, replace_binding, write, Error, FrameStorage, Heap,
    ImplicitThrowable, Instruction, PackedValues, SavedFrame, ThrowableClass, Value, exceptions,
};
use crate::ObjectId;
use exceptions::{ExitEvent, ExitKind};
use super::trace::{self, Trace};

pub(super) enum Raised {
    Existing { root: Value, class: ThrowableClass, terminal: Error },
    Described { class: ThrowableClass, terminal: Error, message: crate::ByteString, trace: Option<Trace> },
    Implicit { fault: ImplicitThrowable, terminal: Error, trace: Option<Trace> },
}

impl Raised {
    pub(super) fn from_operand(value: &Value, heap: &Heap) -> Result<Self, Error> {
        if let Value::Object(id) = value {
            Ok(match heap.throwable(*id)? {
                Some(data) => Self::Existing {
                    root: Value::Object(*id), class: data.class(), terminal: Error::UncaughtThrown(data.class()),
                },
                None => Self::Implicit { fault: ImplicitThrowable::NonThrowable, terminal: Error::ThrowNonThrowable, trace: None },
            })
        } else {
            Ok(Self::Implicit { fault: ImplicitThrowable::NonObject, terminal: Error::ThrowNonObject, trace: None })
        }
    }

    pub(super) fn trace_slot(&mut self) -> Option<&mut Option<Trace>> {
        match self {
            Self::Implicit { trace, .. } | Self::Described { trace, .. } => Some(trace),
            Self::Existing { .. } => None,
        }
    }

    fn class(&self) -> ThrowableClass {
        match self {
            Self::Existing { class, .. } | Self::Described { class, .. } => *class,
            Self::Implicit { fault, .. } => fault.class(),
        }
    }

    pub(super) fn terminal(&self) -> Error {
        match self {
            Self::Existing { terminal, .. } | Self::Implicit { terminal, .. } | Self::Described { terminal, .. } => *terminal,
        }
    }

    fn root(&self) -> Option<&Value> {
        match self {
            Self::Existing { root, .. } => Some(root),
            Self::Implicit { .. } | Self::Described { .. } => None,
        }
    }

    fn materialize(self, heap: &mut Heap) -> Result<ObjectId, Error> {
        match self {
            Self::Existing { root: Value::Object(id), .. } => Ok(id),
            Self::Existing { .. } => Err(Error::InvalidProgram),
            Self::Described { class, message, trace, .. } => {
                let id = heap.new_throwable(class, Some(message), 0, None)?;
                if let Some(trace) = trace { heap.set_throwable_trace(id, trace)?; }
                Ok(id)
            },
            Self::Implicit { fault, trace, .. } => {
                let id = heap.implicit_throwable(fault)?;
                if let Some(trace) = trace { heap.set_throwable_trace(id, trace)?; }
                Ok(id)
            },
        }
    }
}

pub(super) enum Action<'code> {
    Jump { target: usize, cleanup: &'code [usize] },
    Return(Value),
    Raise(Raised),
}

impl Action<'_> {
    fn kind(&self) -> ExitKind {
        match self {
            Self::Jump { target, .. } => ExitKind::Jump(*target),
            Self::Return(_) => ExitKind::Return,
            Self::Raise(raised) => ExitKind::Raise(raised.class()),
        }
    }
}

pub(super) struct Continuation<'code> {
    frame_depth: usize,
    region: usize,
    action: Action<'code>,
}

impl Continuation<'_> {
    pub(super) fn root(&self) -> Option<&Value> {
        match &self.action {
            Action::Return(value) => Some(value),
            Action::Raise(raised) => raised.root(),
            Action::Jump { .. } => None,
        }
    }
}

pub(super) fn resume<'code>(
    region: usize, frame_depth: usize, suspended: &mut Vec<Continuation<'code>>,
) -> Result<Action<'code>, Error> {
    match suspended.pop() {
        Some(saved) if saved.frame_depth == frame_depth && saved.region == region => Ok(saved.action),
        _ => Err(Error::InvalidProgram),
    }
}

pub(super) enum Exit { Next(usize), Return(Value), Uncaught(ObjectId,Error) }

pub(super) struct Unwind<'run, 'code> {
    pub program: &'run mut &'code [Instruction],
    pub slots: &'run mut PackedValues,
    pub stack: &'run mut Vec<SavedFrame<'code>>,
    pub suspended: &'run mut Vec<Continuation<'code>>,
    pub bindings: &'run mut usize,
    pub active_slots: &'run mut usize,
    pub active_method: &'run mut bool,
    pub active_closure: &'run mut Option<ObjectId>,
    pub active_finally: &'run mut bool,
    pub trace_body: &'run mut Option<usize>,
    pub request_hooks:bool,
    pub php_fatal: bool,
    pub file: &'run [u8],
    pub fatal: &'run mut Option<Vec<u8>>,
    pub trace_work: &'run mut usize,
    pub heap: &'run mut Heap,
    pub frame_storage: &'run mut FrameStorage,
    pub next_gc: &'run mut usize,
    pub gc_remaining: &'run mut usize,
    pub work: &'run mut usize,
}

impl<'code> Unwind<'_, 'code> {
    // Unwinding releases only the active frame's local registers. The Closure
    // keeps by-value snapshots and by-reference heap identities unchanged.
    fn clear(&mut self, cleanup: &[usize]) -> Result<(), Error> {
        exceptions::charge(self.work, cleanup.len())?;
        for &slot in cleanup {
            replace_binding(self.heap, self.slots, self.bindings, slot, Value::Undefined, false)?;
        }
        Ok(())
    }

    fn chain(&mut self, raised: Raised, pending: Raised) -> Result<Raised, Error> {
        let needed = usize::from(raised.root().is_none()) + usize::from(pending.root().is_none());
        if needed != 0 && self.heap.live_slots().saturating_add(needed) >= *self.next_gc {
            collect_at_pressure(
                self.heap, self.slots, self.stack, *self.active_slots, self.next_gc, self.gc_remaining,
                self.suspended, *self.active_closure, &[raised.root(), pending.root()],
            )?;
        }
        let class = raised.class();
        let terminal = raised.terminal();
        let id = raised.materialize(self.heap)?;
        let previous = pending.materialize(self.heap)?;
        self.heap.chain_throwables(id, previous, self.work)?;
        Ok(Raised::Existing { root: Value::Object(id), class, terminal })
    }

    #[cold]
    #[inline(never)]
    pub(super) fn route(mut self, mut action: Action<'code>, mut pc: usize, mut before: usize) -> Result<Exit, Error> {
        loop {
            match exceptions::exit_event(self.program, pc, before, action.kind(), self.work)? {
                Some(ExitEvent::Enter { region, entry, cleanup }) => {
                    self.clear(cleanup)?;
                    crate::memory::reserve(self.suspended, 1, exceptions::MAX_CONTINUATIONS)?;
                    self.suspended.push(Continuation { frame_depth: self.stack.len(), region, action });
                    return Ok(Exit::Next(entry));
                }
                Some(ExitEvent::Override { region, cleanup }) => {
                    let pending = resume(region, self.stack.len(), self.suspended)?;
                    self.clear(cleanup)?;
                    action = match (action, pending) {
                        (Action::Raise(raised), Action::Raise(pending)) =>
                            Action::Raise(self.chain(raised, pending)?),
                        (replacement, _) => replacement,
                    };
                    before = region;
                }
                Some(ExitEvent::Catch { clause, cleanup }) => {
                    self.clear(cleanup)?;
                    if let Some(dst) = clause.binding {
                        if *self.active_method && dst==0 { return Err(Error::InvalidProgram); }
                        let Action::Raise(raised) = action else { return Err(Error::InvalidProgram); };
                        if raised.root().is_none() && self.heap.live_slots() >= *self.next_gc {
                            collect_at_pressure(
                                self.heap, self.slots, self.stack, *self.active_slots, self.next_gc,
                                self.gc_remaining, self.suspended, *self.active_closure, &[],
                            )?;
                        }
                        let id = raised.materialize(self.heap)?;
                        write(self.heap, self.slots, dst, Value::Object(id))?;
                    }
                    return Ok(Exit::Next(clause.target));
                }
                None => match action {
                    Action::Jump { target, cleanup } => {
                        self.clear(cleanup)?;
                        return Ok(Exit::Next(target));
                    }
                    Action::Return(value) => return Ok(Exit::Return(value)),
                    Action::Raise(raised) => {
                        let Some(frame) = self.stack.pop() else {
                            let terminal = raised.terminal();
                            if self.php_fatal || self.request_hooks {
                                if raised.root().is_none() && self.heap.live_slots() >= *self.next_gc {
                                    collect_at_pressure(self.heap, self.slots, self.stack, *self.active_slots, self.next_gc,
                                                        self.gc_remaining, self.suspended, *self.active_closure, &[])?;
                                }
                                let id = raised.materialize(self.heap)?;
                                if self.request_hooks{return Ok(Exit::Uncaught(id,terminal))}
                                *self.fatal = Some(trace::render(self.heap, id, self.file, true, usize::MAX, self.trace_work)?);
                            }
                            return Err(terminal);
                        };
                        action = Action::Raise(raised);
                        // No closure snapshot commit: PHP capture semantics
                        // are independent of normal versus exceptional exit.
                        exceptions::charge(self.work, self.slots.len() + 1)?;
                        release_frame_bindings(self.heap, self.slots, *self.bindings, false)?;
                        *self.active_slots = self.active_slots.checked_sub(self.slots.len()).ok_or(Error::InvalidProgram)?;
                        let finished = std::mem::replace(self.slots, frame.slots);
                        self.frame_storage.recycle(finished);
                        *self.bindings = frame.bindings;
                        *self.program = frame.code;
                        *self.active_method = frame.method;
                        *self.active_closure = frame.closure;
                        *self.active_finally = frame.finally;
                        *self.trace_body = frame.trace_body;
                        pc = frame.resume.checked_sub(1).ok_or(Error::InvalidProgram)?;
                        if let Some(Instruction::CloneCall{args,..})=self.program.get(pc){
                            // The caller never receives a failed clone. Other
                            // references published by the hook remain roots.
                            super::replace(self.slots,args[0],Value::Undefined)?;
                        }
                        before = pc;
                    }
                },
            }
        }
    }
}
