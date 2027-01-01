//! A suspended Fiber call owns the Generator method activation. A Fiber pause
//! is separate from a PHP yield and leaves the method at its current phase.
use super::*;

#[derive(Clone, Copy, Eq, PartialEq)]
enum Phase {
    Begin,
    Initialize,
    Advance,
}

pub(super) enum Progress {
    Returned(V),
    Suspended(V),
}

pub(super) enum Pull {
    Ready(Option<Pair>),
    Suspended(V),
}

pub(in crate::execution::units) struct Pending {
    receiver: V,
    method: String,
    phase: Phase,
    argument: Option<V>,
    site: Option<call_trace::Site>,
    owner: ObjectId,
    external: bool,
    pub(in crate::execution::units) delivery: fibers::Delivery,
}

impl Pending {
    pub(super) fn roots<'a>(&'a self, roots: &mut Vec<&'a V>) {
        roots.push(&self.receiver);
        roots.extend(self.argument.iter());
        self.delivery.roots(roots);
    }

    fn receiver_id(&self) -> R<ObjectId> {
        match self.receiver {
            V::Object(id) => Ok(id),
            _ => Err("generator receiver identity".into()),
        }
    }
}

impl Request {
    pub(in crate::execution::units) fn prepare_generator_call(
        &mut self, frame: &mut Frame, statement: &Tokens,
    ) -> R<Option<Pending>> {
        let Some(V::Object(owner)) = self.active_fibers.last().map(V::share) else { return Ok(None) };
        let (mut expression, mut delivery) = fibers::delivery(statement);
        while let [group] = expression {
            if group.s() != "(" {
                break;
            }
            expression = group.body();
        }
        if let [function, group] = expression {
            let name = function.s();
            if control::label(name) && group.s() == "(" && !self.function_at(&frame.ctx, name)
                .is_some_and(|target| target.params.has_ampersand())
                && self.has_function(&name.to_ascii_lowercase())
            {
                delivery = fibers::Delivery::Invoke(name.into(), function.source_line(), Box::new(delivery));
                expression = group.body();
            }
        }
        let [object, member, method, group] = expression else { return Ok(None) };
        if member.s() != "->" || group.s() != "(" || !object.s().starts_with('$')
            || variable_names::indirect(object.s())
        {
            return Ok(None);
        }
        let name = method.s().to_ascii_lowercase();
        if !matches!(name.as_str(), "current" | "key" | "valid" | "next" | "rewind" | "send") {
            return Ok(None);
        }
        let Some(value) = frame.vars.get(object.s()) else { return Ok(None) };
        let V::Object(receiver) = self.heap.dereference(value).map_err(|_| "generator receiver reference")? else {
            return Ok(None);
        };
        if self.generators.get(receiver).is_none_or(|state| state.fiber_owner.is_some()) {
            return Ok(None);
        }
        let receiver = *receiver;
        let arguments = self.arguments_for(frame, group.body(), None)?;
        let state = self.generators.get(&receiver).ok_or("generator activation")?;
        if let Some((class, message)) = self.generator_precondition(state, &name, &arguments.values)? {
            return self.generator_native_error(receiver, method.s(), &arguments.values, true, class, message);
        }
        Ok(Some(Pending {
            receiver: V::Object(receiver),
            method: name,
            phase: Phase::Begin,
            argument: arguments.values.into_iter().next(),
            site: self.call_trace.site,
            owner,
            external: true,
            delivery,
        }))
    }

    pub(super) fn continue_generator_call(&mut self, pending: &mut Pending, input: Option<V>) -> R<Progress> {
        self.run_generator_activation(pending, |request, generator, pending| {
            request.drive_generator_phase(generator, pending, input)
        })
    }

    pub(super) fn inject_generator_exception(&mut self, pending: &mut Pending, value: V) -> R<()> {
        self.run_generator_activation(pending, |request, generator, _| {
            request.gen_catch(generator, value)?;
            Ok(Progress::Suspended(V::Null))
        }).map(|_| ())
    }

    fn run_generator_activation(
        &mut self, pending: &mut Pending,
        run: impl FnOnce(&mut Self, &mut Generator, &mut Pending) -> R<Progress>,
    ) -> R<Progress> {
        let id = pending.receiver_id()?;
        let owner = pending.owner;
        let method = pending.method.clone();
        let state = self.generators.get(&id).ok_or("generator activation")?;
        if state.fiber_owner.is_some_and(|current| current != owner || pending.phase == Phase::Begin) {
            return self.native_exception("Error", "Cannot resume an already running generator".into());
        }
        self.enter(1)?;
        let Some(mut generator) = self.generators.remove(&id) else {
            self.depth -= 1;
            return Err("missing generator activation".into());
        };
        generator.fiber_owner = Some(owner);
        let site = self.call_trace.site;
        self.call_trace.site = pending.site;
        let trace: Rc<[V]> = pending.argument.iter().map(V::share).collect();
        let mut result = self.with_generator_frame(&mut generator, id, &method, trace, pending.external, |request, generator| {
            run(request, generator, pending)
        });
        self.call_trace.site = site;
        if result.is_err() && self.thrown.is_some() {
            generator.aborted = true;
            let exception = self.thrown.take();
            match self.gen_return(&mut generator, V::Null) {
                Ok(()) => self.thrown = exception,
                Err(error) => result = Err(error),
            }
        }
        if !matches!(result, Ok(Progress::Suspended(_))) {
            generator.fiber_owner = None;
        }
        self.depth -= 1;
        self.generators.insert(id, generator);
        result
    }

    fn drive_generator_phase(
        &mut self, generator: &mut Generator, pending: &mut Pending, mut input: Option<V>,
    ) -> R<Progress> {
        if pending.phase != Phase::Advance && generator.result.is_none()
            && (pending.phase == Phase::Initialize || generator.count == 0)
        {
            pending.phase = Phase::Initialize;
            self.resume(generator, input.take())?;
            if let Some(value) = generator.fiber_pause.take() {
                return Ok(Progress::Suspended(value));
            }
        }
        if matches!(pending.method.as_str(), "next" | "send") && generator.result.is_none() {
            if pending.phase != Phase::Advance {
                input = pending.argument.as_ref().map(V::share);
                pending.phase = Phase::Advance;
            }
            self.resume(generator, input)?;
            if let Some(value) = generator.fiber_pause.take() {
                return Ok(Progress::Suspended(value));
            }
        }
        let value = match pending.method.as_str() {
            "current" | "send" => generator.item.as_ref().map_or(V::Null, |pair| pair.1.share()),
            "key" => generator.item.as_ref().map_or(V::Null, |pair| pair.0.share()),
            "valid" => V::Bool(generator.item.is_some()),
            _ => V::Null,
        };
        Ok(Progress::Returned(value))
    }

    pub(super) fn pull_generator_cursor(
        &mut self, cursor: &mut Cursor, sent: Option<V>, owner: Option<ObjectId>,
    ) -> R<Pull> {
        let Some(owner) = owner else { return self.pull(cursor, sent).map(Pull::Ready) };
        let Cursor::Object(V::Object(id), started, _, _, stored) = cursor else {
            return self.pull(cursor, sent).map(Pull::Ready);
        };
        let id = *id;
        if !self.generators.contains_key(&id) {
            return self.pull_fiber_iterator(cursor, sent);
        }
        let (mut pending, input) = if let CursorActivation::Generator(pending) = std::mem::take(stored) {
            (pending, sent)
        } else {
            let method = if !*started { "current" } else if sent.is_some() { "send" } else { "next" };
            let pending = Box::new(Pending {
                receiver: V::Object(id),
                method: method.into(),
                phase: Phase::Begin,
                argument: sent,
                site: self.call_trace.site,
                owner,
                external: false,
                delivery: fibers::Delivery::Discard,
            });
            *started = true;
            (pending, None)
        };
        self.work = self.work.checked_sub(1).ok_or("generator cursor work limit")?;
        match self.continue_generator_call(&mut pending, input)? {
            Progress::Returned(_) => Ok(Pull::Ready(self.generators.get(&id)
                .and_then(|generator| generator.item.as_ref())
                .map(|(key, value)| (key.share(), value.share())))),
            Progress::Suspended(value) => {
                *stored = CursorActivation::Generator(pending);
                Ok(Pull::Suspended(value))
            }
        }
    }

    pub(super) fn close_generator_call(&mut self, pending: &Pending) -> R<()> {
        let id = pending.receiver_id()?;
        if self.generators.get(&id).is_some_and(|generator| generator.fiber_owner == Some(pending.owner)) {
            self.force_close_generator(id)?;
        }
        Ok(())
    }
}
