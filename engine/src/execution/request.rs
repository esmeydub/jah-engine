//! Request-local registration and finalization. All PHP values stay in
//! ordinary GC-visible slots. Metadata contains only indices and serials.
use super::*;
pub(crate) const ARGS: usize = 8;
const MAX: usize = 32;
const DTORS: usize = 64;
const HANDLERS: usize = 4 + ARGS;
const QUEUE: usize = HANDLERS + MAX;
const OBJECTS: usize = QUEUE + MAX * (ARGS + 1);
pub(crate) const ROOTS: usize = OBJECTS + DTORS;
#[derive(Default)]
pub(super) struct State {
    pub start: Option<usize>,
    pub base: usize,
    pub status: i32,

    pub pending: bool,
    pub handling: Option<usize>,
    pub shutdown: bool,
    serial: usize,
    handlers: Vec<usize>,
    queue: Vec<usize>,
    next: usize,
    objects: Vec<(usize, crate::ObjectId, usize)>,
}
fn home<'a>(stack: &'a mut [SavedFrame<'_>], slots: &'a mut PackedValues) -> &'a mut PackedValues {
    match stack.first_mut() {
        Some(f) => &mut f.slots,
        None => slots,
    }
}
impl State {
    pub fn new(code: &[Instruction]) -> Self {
        if let Some(Instruction::RequestEnd { base }) = code.last() {
            Self {
                start: code.len().checked_sub(3),
                base: *base,
                ..Self::default()
            }
        } else {
            Self::default()
        }
    }
    pub fn set(
        &mut self,
        stack: &mut [SavedFrame<'_>],
        slots: &mut PackedValues,
        callback: Option<Value>,
    ) -> Result<Value, Error> {
        let h = home(stack, slots);
        let first = self.base + HANDLERS;
        let n = self.handlers.len();
        if let Some(value) = callback {
            if n >= MAX {
                return Err(Error::ResourceLimit);
            }
            let old = if n == 0 || self.handling == self.handlers.last().copied() {
                Value::Null
            } else {
                h.get(first + n - 1).ok_or(Error::InvalidSlot)?.share()
            };
            crate::memory::reserve(&mut self.handlers, 1, MAX)?;
            self.serial = self.serial.checked_add(1).ok_or(Error::ResourceLimit)?;
            replace(h, first + n, value)?;
            self.handlers.push(self.serial);
            Ok(old)
        } else {
            if self.handlers.pop().is_some() {
                replace(h, first + n - 1, Value::Undefined)?;
            }
            Ok(Value::Bool(true))
        }
    }
    pub fn register(
        &mut self,
        stack: &mut [SavedFrame<'_>],
        slots: &mut PackedValues,
        heap: &Heap,
        args: &[usize],
    ) -> Result<(), Error> {
        if self.queue.len() >= MAX {
            return Err(Error::ResourceLimit);
        }
        crate::memory::reserve(&mut self.queue, 1, MAX)?;
        let dst = self.base + QUEUE + self.queue.len() * (ARGS + 1);
        for (i, &slot) in args.iter().enumerate() {
            let v = read(heap, slots, slot)?.share();
            replace(home(stack, slots), dst + i, v)?;
        }
        self.queue.push(args.len() - 1);
        Ok(())
    }
    pub fn uncaught(
        &mut self,
        slots: &mut PackedValues,
        id: crate::ObjectId,
    ) -> Result<bool, Error> {
        let Some(&serial) = self.handlers.last() else {
            return Ok(false);
        };
        if self.handling == Some(serial) {
            return Ok(false);
        }
        let callback = slots
            .get(self.base + HANDLERS + self.handlers.len() - 1)
            .ok_or(Error::InvalidSlot)?
            .share();
        if matches!(callback, Value::Null) {
            return Ok(false);
        }
        replace(slots, self.base + 1, Value::Object(id))?;
        replace(slots, self.base + 2, callback)?;
        self.handling = Some(serial);
        self.pending = true;
        Ok(true)
    }
    pub fn stop_queue(&mut self) {
        self.next = self.queue.len();
    }
    pub fn poll(&mut self, slots: &mut PackedValues) -> Result<Option<usize>, Error> {
        let dst = self.base + 2;
        if self.pending {
            self.pending = false;
            let exception = slots.get(self.base + 1).ok_or(Error::InvalidSlot)?.share();
            replace(slots, dst + 1, exception)?;
            return Ok(Some(1));
        }
        self.handling = None;
        for i in self.base + 1..=dst + ARGS + 1 {
            replace(slots, i, Value::Undefined)?;
        }
        self.shutdown = true;
        let Some(&n) = self.queue.get(self.next) else {
            return Ok(None);
        };
        let src = self.base + QUEUE + self.next * (ARGS + 1);
        self.next += 1;
        for i in 0..=n {
            let v = std::mem::replace(
                slots.get_mut(src + i).ok_or(Error::InvalidSlot)?,
                Value::Undefined,
            );
            replace(slots, dst + i, v)?;
        }
        Ok(Some(n))
    }
    pub fn track(
        &mut self,
        stack: &mut [SavedFrame<'_>],
        slots: &mut PackedValues,
        id: crate::ObjectId,
        function: usize,
    ) -> Result<(), Error> {
        if self.objects.len() >= DTORS {
            return Err(Error::ResourceLimit);
        }
        crate::memory::reserve(&mut self.objects, 1, DTORS)?;
        let first = self.base + OBJECTS;
        let h = home(stack, slots);
        let slot = (first..first + DTORS)
            .find(|&i| matches!(h.get(i), Some(Value::Undefined)))
            .ok_or(Error::ResourceLimit)?;
        replace(h, slot, Value::Object(id))?;
        self.objects.push((slot, id, function));
        Ok(())
    }
    // Exclude the finalization registry itself from reachability. Recheck after
    // each method because user code may retain or release another receiver.
    #[allow(clippy::too_many_arguments)]
    pub fn take(
        &mut self,
        heap: &Heap,
        stack: &mut [SavedFrame<'_>],
        slots: &mut PackedValues,
        suspended: &[Continuation<'_>],
        active: Option<crate::ObjectId>,
        shutdown: bool,
        work: &mut usize,
    ) -> Result<Option<(crate::ObjectId, usize)>, Error> {
        if self.objects.is_empty() {
            return Ok(None);
        }
        let index = if shutdown {
            self.objects.len() - 1
        } else {
            let mut roots = Vec::new();
            let mut closures = Vec::new();
            crate::memory::reserve(&mut closures, stack.len() + 1, MAX_CALL_DEPTH + 1)?;
            for id in stack.iter().filter_map(|f| f.closure).chain(active) {
                closures.push(Value::Object(id));
            }
            let first = self.base + OBJECTS;
            for (frame, values) in stack
                .iter()
                .map(|f| &f.slots)
                .chain(std::iter::once(&*slots))
                .enumerate()
            {
                *work = work.checked_sub(values.len()).ok_or(Error::ResourceLimit)?;
                for (i, v) in values.as_slice().iter().enumerate() {
                    if frame == 0 && (first..first + DTORS).contains(&i) {
                        continue;
                    }
                    if matches!(v, Value::Object(_) | Value::Reference(_))
                        || matches!(v,Value::Array(a) if a.has_identity_edges())
                    {
                        crate::memory::reserve(&mut roots, 1, MAX_ACTIVE_SLOTS)?;
                        roots.push(v)
                    }
                }
            }
            for v in suspended
                .iter()
                .filter_map(Continuation::root)
                .chain(&closures)
            {
                crate::memory::reserve(
                    &mut roots,
                    1,
                    MAX_ACTIVE_SLOTS + exceptions::MAX_CONTINUATIONS + MAX_CALL_DEPTH + 1,
                )?;
                roots.push(v)
            }
            let Some(i) = heap.unreachable_receiver(&roots, &self.objects, work)? else {
                return Ok(None);
            };
            i
        };
        let (slot, id, function) = self.objects.remove(index);
        replace(home(stack, slots), slot, Value::Undefined)?;
        Ok(Some((id, function)))
    }
}

pub(super) fn invalid_callback(value: &Value, limit: usize) -> Result<ByteString, Error> {
    let prefix =
        b"set_exception_handler(): Argument #1 ($callback) must be a valid callback or null, ";
    Ok(match value {
        Value::Bytes(name) => ByteString::from_slices(
            &[
                prefix,
                b"function \"",
                name.as_bytes(),
                b"\" not found or invalid function name",
            ],
            limit,
            limit,
        )?,
        Value::Array(a) => {
            let Some(Value::Bytes(owner)) = a.get(&ArrayKey::int(0)) else {
                return Err(Error::UnsupportedOperands);
            };
            ByteString::from_slices(
                &[prefix, b"class \"", owner.as_bytes(), b"\" not found"],
                limit,
                limit,
            )?
        }
        _ => return Err(Error::UnsupportedOperands),
    })
}
