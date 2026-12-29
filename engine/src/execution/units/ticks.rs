//! Executable PHP statements can dispatch request-local callbacks at the
//! interval declared by their lexical scope.
use super::*;

#[derive(Default)]
pub(super) struct Dispatcher {
    callbacks: Vec<(V, Vec<V>)>,
    count: usize,
    running: bool,
}

impl Dispatcher {
    pub(super) fn roots<'a>(&'a self, roots: &mut Vec<&'a V>) {
        for (callback, arguments) in &self.callbacks {
            roots.push(callback);
            roots.extend(arguments);
        }
    }
}

pub(super) fn directive(tokens: &Tokens) -> Option<R<usize>> {
    parts(tokens).find(|pair| s(pair, 0) == "ticks").map(|pair| {
        if pair.len() == 3 && s(pair, 1) == "=" {
            return s(pair, 2).parse::<usize>().map_err(|_| "ticks must be a non-negative integer".into());
        }
        Err("tick directive".into())
    })
}

impl Request {
    pub(super) fn register_tick(&mut self, arguments: &[V]) -> R<V> {
        let Some((callback, args)) = arguments.split_first() else {
            return self.native_exception("ArgumentCountError", "register_tick_function() expects at least 1 argument, 0 given".into());
        };
        if !self.callable(callback) {
            return self.native_exception("TypeError", "register_tick_function(): Argument #1 ($callback) must be a valid callback".into());
        }
        if self.ticks.callbacks.len() >= 128 {
            return Err("tick callback limit".into());
        }
        self.ticks.callbacks.push((callback.share(), args.iter().map(V::share).collect()));
        Ok(V::Bool(true))
    }

    pub(super) fn unregister_tick(&mut self, callback: &V) -> R<V> {
        let mut indices = Vec::new();
        for (index, (registered, _)) in self.ticks.callbacks.iter().enumerate() {
            if yes(&expr::binary("===", registered, callback)?)? { indices.push(index); }
        }
        for index in indices.into_iter().rev() {
            self.ticks.callbacks.remove(index);
        }
        Ok(V::Null)
    }

    pub(super) fn tick_statement(&mut self, frame: &Frame) -> R<()> {
        let rate = frame.ctx.ticks;
        if rate == 0 || self.ticks.running { return Ok(()); }
        self.ticks.count += 1;
        if self.ticks.count < rate { return Ok(()); }
        self.ticks.count = 0;
        let callbacks: Vec<_> = self.ticks.callbacks.iter()
            .map(|(callback, values)| (callback.share(), values.iter().map(V::share).collect()))
            .collect();
        self.ticks.running = true;
        let outcome = callbacks.into_iter().try_for_each(|(callback, args)| self.invoke(&callback, args).map(|_| ()));
        self.ticks.running = false;
        outcome
    }

    pub(super) fn run_tick_declare(&mut self, frame: &mut Frame, rate: usize, body: &Tokens) -> R<(Flow, usize)> {
        if s(body, 0) == ";" {
            frame.ctx.ticks = rate;
            self.tick_statement(frame)?;
            return Ok((Flow::Next, 1));
        }
        let (body, consumed) = match s(body, 0) {
            "{" => (body[0].body(), 1),
            ":" => {
                let end = seek(body, "enddeclare")?;
                let consumed = end + 1 + usize::from(s(body, end + 1) == ";");
                (&body[1..end], consumed)
            }
            _ => {
                let end = seek(body, ";")? + 1;
                (&body[..end], end)
            }
        };
        let previous = std::mem::replace(&mut frame.ctx.ticks, rate);
        let result = self.block(frame, body);
        frame.ctx.ticks = previous;
        result.map(|flow| (flow, consumed))
    }
}
