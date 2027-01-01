//! Iterator callbacks may suspend while a Fiber drives a delegated generator.
//! Retain the cursor phase and any returned value until its key is available.
use super::*;
use super::fiber_bridge::Pull;

#[derive(Clone, Copy)]
enum Phase {
    Rewind,
    Next,
    Valid,
    Current,
    Key,
}

impl Phase {
    fn method(self) -> &'static str {
        match self {
            Self::Rewind => "rewind",
            Self::Next => "next",
            Self::Valid => "valid",
            Self::Current => "current",
            Self::Key => "key",
        }
    }
}

pub(in crate::execution::units) struct Pending {
    phase: Phase,
    value: Option<V>,
    call: Option<fiber_calls::Pending>,
}

impl Pending {
    pub(super) fn roots<'a>(&'a self, roots: &mut Vec<&'a V>) {
        roots.extend(self.value.iter());
        if let Some(call) = &self.call {
            call.roots(roots);
        }
    }
}

impl Request {
    pub(super) fn pull_fiber_iterator(&mut self, cursor: &mut Cursor, mut sent: Option<V>) -> R<Pull> {
        let Cursor::Object(V::Object(source), started, _, reference, activation) = cursor else {
            return self.pull(cursor, sent).map(Pull::Ready);
        };
        let id = *source;
        if *reference || self.iters_have_native_storage(id) {
            return self.pull(cursor, sent).map(Pull::Ready);
        }
        self.work = self.work.checked_sub(1).ok_or("fiber iterator work limit")?;
        let class = self.object_class(&V::Object(id))?;
        let mut pending = match std::mem::take(activation) {
            CursorActivation::Iterator(pending) => pending,
            CursorActivation::Idle => Box::new(Pending {
                phase: if *started { Phase::Next } else { Phase::Rewind },
                value: None,
                call: None,
            }),
            CursorActivation::Generator(_) => return Err("inconsistent generator cursor state".into()),
        };
        *started = true;
        loop {
            let name = pending.phase.method();
            if pending.call.is_none() {
                if let Some(function) = self.method(&class, name).filter(|function| {
                    function.visibility == "public" && !function.ctx.static_function
                        && !function.body.is_generator()
                        && self.reaches_suspend(&function.ctx, &function.body.code, &mut HashSet::new())
                }) {
                    pending.call = Some(self.prepared_method_fiber_call(function, &class, id)?);
                }
            }
            let result = if let Some(call) = &mut pending.call {
                let Some(value) = self.run_fiber_call(call, sent.take())? else {
                    let value = call.execution.item.take().map_or(V::Null, |pair| pair.1);
                    *activation = CursorActivation::Iterator(pending);
                    return Ok(Pull::Suspended(value));
                };
                pending.call = None;
                value
            } else {
                self.dispatch(&Frame::default(), &V::Object(id), name, vec![])?
            };
            pending.phase = match pending.phase {
                Phase::Rewind | Phase::Next => Phase::Valid,
                Phase::Valid if yes(&result)? => Phase::Current,
                Phase::Valid => return Ok(Pull::Ready(None)),
                Phase::Current => {
                    pending.value = Some(result);
                    Phase::Key
                }
                Phase::Key => return Ok(Pull::Ready(Some((result, pending.value.take().ok_or("iterator current")?)))),
            };
        }
    }

    fn iters_have_native_storage(&self, id: ObjectId) -> bool {
        self.iterators.contains_key(&id) || self.has_object_iterator(id) || self.lazy_objects.contains_key(&id)
    }

    pub(super) fn close_iterator_call(&mut self, mut pending: Pending) -> R<()> {
        if let Some(call) = &mut pending.call {
            self.close_fiber_call(call)?;
        }
        Ok(())
    }

    pub(super) fn throw_into_iterator(&mut self, pending: &mut Pending, value: V) -> R<()> {
        let call = pending.call.as_mut().ok_or("iterator callback not suspended")?;
        self.unwind_fiber_call(call, value)
    }
}
