//! Request-local error handlers. Values live in reserved main-frame slots,
//! not in this index. Suspended frames thus retain their ordinary GC roots.
use super::*;
use crate::ini::Settings;
pub(crate) const MAX: usize = 32;
#[derive(Debug, Clone, Copy)]
pub enum DiagnosticEvent {
    Read,
    Quiet,
    Interpolation,
    Increment,
    Decrement,
    Length,
    DeprecatedCall,
    BuiltinDeprecation,
    FatalDeprecation,
    User,
}
use DiagnosticEvent::*;

#[derive(Clone, Copy)]
struct Entry {
    slot: usize,
    mask: i64,
    id: i64,
}
#[derive(Default)]
pub(super) struct Handlers {
    entries: Vec<Entry>,
    serial: i64,
}

fn active(stack: &[SavedFrame<'_>], id: i64) -> bool {
    stack
        .iter()
        .rev()
        .any(|f| match f.code.get(f.resume.wrapping_sub(1)) {
            Some(Instruction::HandlerCall { callable, .. }) => {
                matches!(f.slots.get(callable+1),Some(Value::Int(ticket)) if *ticket==id)
            }
            _ => false,
        })
}
impl Handlers {
    fn current(
        &self,
        stack: &[SavedFrame<'_>],
        slots: &PackedValues,
        level: i64,
    ) -> Result<(Value, i64), Error> {
        let Some(e) = self.entries.last() else {
            return Ok((Value::Null, 0));
        };
        if e.mask & level == 0 || active(stack, e.id) {
            return Ok((Value::Null, 0));
        }
        let home = stack.first().map_or(slots, |f| &f.slots);
        Ok((home.get(e.slot).ok_or(Error::InvalidSlot)?.share(), e.id))
    }
    pub(super) fn install(
        &mut self,
        stack: &mut [SavedFrame<'_>],
        slots: &mut PackedValues,
        root: usize,
        callback: Value,
        mask: i64,
    ) -> Result<Value, Error> {
        let previous = self
            .entries
            .last()
            .filter(|e| !active(stack, e.id))
            .map(|e| e.slot);
        let home = match stack.first_mut() {
            Some(f) => &mut f.slots,
            None => slots,
        };
        let old = match previous {
            Some(i) => home.get(i).ok_or(Error::InvalidSlot)?.share(),
            None => Value::Null,
        };
        if self.entries.len() >= MAX {
            return Err(Error::ResourceLimit);
        }
        crate::memory::reserve(&mut self.entries, 1, MAX)?;
        let slot = root
            .checked_add(self.entries.len())
            .ok_or(Error::InvalidSlot)?;
        self.serial = self.serial.checked_add(1).ok_or(Error::ResourceLimit)?;
        replace(home, slot, callback)?;
        self.entries.push(Entry {
            slot,
            mask,
            id: self.serial,
        });
        Ok(old)
    }
    pub(super) fn restore(
        &mut self,
        stack: &mut [SavedFrame<'_>],
        slots: &mut PackedValues,
    ) -> Result<(), Error> {
        if let Some(e) = self.entries.pop() {
            let home = match stack.first_mut() {
                Some(f) => &mut f.slots,
                None => slots,
            };
            replace(home, e.slot, Value::Undefined)?;
        }
        Ok(())
    }

    // Layout: expression result, callback, registration id, four PHP arguments,
    // callback result. Reuse the same slots on every loop iteration.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare(
        &self,
        heap: &Heap,
        slots: &mut PackedValues,
        stack: &[SavedFrame<'_>],
        ctx: diagnostics::Context<'_>,
        base: usize,
        src: usize,
        event: DiagnosticEvent,
        level: i64,
        limit: usize,
        work: &mut usize,
    ) -> Result<(), Error> {
        let input = read_raw(heap, slots, src)?;
        let mut severity = 0;
        let mut text: &[u8] = b"";
        let mut prefix: &[u8] = b"";
        let result = match event {
            Read | Quiet if matches!(input, Value::Undefined) => {
                if matches!(event, Read) {
                    severity = 2;
                    prefix = b"Undefined variable $";
                    text = trace::variable(ctx.source.layout, ctx.body, src)
                        .ok_or(Error::UndefinedSlot)?;
                }
                Value::Null
            }
            Interpolation if matches!(input, Value::Array(_)) => {
                severity = 2;
                text = b"Array to string conversion";
                Value::Bytes(ByteString::from_bytes(b"Array", limit)?)
            }
            Length if matches!(input, Value::Null) && !ctx.source.layout.strict_types => {
                severity = 8192;
                text=b"strlen(): Passing null to parameter #1 ($string) of type string is deprecated";
                Value::Bytes(ByteString::from_bytes(b"", limit)?)
            }
            FatalDeprecation => {
                if level == 256 {
                    severity = 8192;
                    text=b"Passing E_USER_ERROR to trigger_error() is deprecated since 8.4, throw an exception or call exit with a string message instead";
                }
                Value::Null
            }
            User | DeprecatedCall | BuiltinDeprecation => {
                let Value::Bytes(message) = input else {
                    return Err(Error::UnsupportedOperands);
                };
                severity = match event {
                    DeprecatedCall => 16384,
                    BuiltinDeprecation => 8192,
                    _ => level,
                };
                text = message.as_bytes();
                Value::Bool(true)
            }
            Increment | Decrement => {
                let inc = matches!(event, Increment);
                match input {
                    Value::Bool(_) | Value::Null if !(inc && matches!(input, Value::Null)) => {
                        severity = 2;
                        text=match (inc,input) {
                            (true,_)=>b"Increment on type bool has no effect, this will change in the next major version of PHP",
                            (_,Value::Null)=>b"Decrement on type null has no effect, this will change in the next major version of PHP",
                            _=>b"Decrement on type bool has no effect, this will change in the next major version of PHP",
                        };
                        input.share()
                    }
                    Value::Bytes(s) => {
                        string_increment::charge(work, s.len())?;
                        match string_increment::update(s, inc, limit) {
                            Err(Error::UnsupportedOperands) => {
                                string_increment::charge(work, s.len())?;
                                severity = 8192;
                                text = string_increment::message(s, inc);
                                string_increment::after_diagnostic(s, inc, limit)?
                            }
                            result => result?,
                        }
                    }
                    _ => binary(
                        if inc {
                            Op::IncrementNumeric
                        } else {
                            Op::DecrementNumeric
                        },
                        input,
                        &Value::Int(1),
                        limit,
                    )?,
                }
            }
            _ => input.share(),
        };
        if severity == 0 {
            replace(slots, base + 1, Value::Null)?;
            replace(slots, base + 3, Value::Int(0))?;
        } else {
            let message = ByteString::from_slices(&[prefix, text], limit, limit)?;
            let line = if matches!(event, DeprecatedCall) {
                let caller = stack.last().ok_or(Error::InvalidProgram)?;
                let pc = caller.resume.wrapping_sub(1);
                match caller.code.get(pc) {
                    Some(Instruction::HandlerCall { args, .. }) => {
                        let slot = *args.get(3).ok_or(Error::InvalidProgram)?;
                        let Some(Value::Int(line)) = caller.slots.get(slot) else {
                            return Err(Error::InvalidProgram);
                        };
                        u32::try_from(*line).map_err(|_| Error::InvalidProgram)?
                    }
                    Some(Instruction::RequestCall { .. }) => 0,
                    _ => {
                        trace::site(ctx.source.layout, caller.trace_body, pc).map_or(0, |s| s.line)
                    }
                }
            } else {
                trace::site(ctx.source.layout, ctx.body, ctx.pc)
                    .ok_or(Error::InvalidProgram)?
                    .line
            };
            let (callback, id) = self.current(stack, slots, severity)?;
            replace(slots, base + 1, callback)?;
            replace(slots, base + 2, Value::Int(id))?;
            replace(slots, base + 3, Value::Int(severity))?;
            replace(slots, base + 4, Value::Bytes(message))?;
            replace(
                slots,
                base + 5,
                Value::Bytes(ByteString::from_bytes(
                    if line == 0 {
                        b"Unknown"
                    } else {
                        ctx.source.file
                    },
                    limit,
                )?),
            )?;
            replace(slots, base + 6, Value::Int(i64::from(line)))?;
        }
        replace(slots, base, result)
    }
}
pub(super) fn finish(
    slots: &mut PackedValues,
    base: usize,
    settings: Option<Settings>,
    output: &mut Vec<u8>,
    limit: usize,
) -> Result<(), Error> {
    let Some(Value::Int(level)) = slots.get(base + 3) else {
        return Err(Error::InvalidProgram);
    };
    if *level != 0 && matches!(slots.get(base + 7), Some(Value::Bool(false))) {
        let (Some(Value::Bytes(message)), Some(Value::Bytes(file)), Some(Value::Int(line))) = (
            slots.get(base + 4),
            slots.get(base + 5),
            slots.get(base + 6),
        ) else {
            return Err(Error::InvalidProgram);
        };
        if settings.is_some_and(|s| s.displays(*level as i32)) {
            let heading: &[u8] = match level {
                1024 => b"\nNotice: ",
                8192 | 16384 => b"\nDeprecated: ",
                256 => b"\nFatal error: ",
                _ => b"\nWarning: ",
            };
            diagnostics::render_at(
                output,
                limit,
                file.as_bytes(),
                *line as u32,
                heading,
                &[message.as_bytes()],
            )?;
        }
        if *level == 256 {
            return Err(Error::ExitStatus(255));
        }
    }
    for slot in base + 1..=base + 7 {
        replace(slots, slot, Value::Undefined)?;
    }
    Ok(())
}
