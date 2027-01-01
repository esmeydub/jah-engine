//! Closing a generator unwinds its pending cleanup before releasing its frame.
use super::*;

impl Request {
    pub(in crate::execution::units) fn force_close_generator(&mut self, id: ObjectId) -> R<()> {
        let Some(mut generator) = self.generators.remove(&id) else { return Ok(()) };
        let result = self.gen_return(&mut generator, V::Null);
        self.generators.insert(id, generator);
        result
    }

    pub(in crate::execution::units) fn close_generators(&mut self, shutdown: bool) -> R<()> {
        let mut ids: Vec<_> = self
            .generators
            .keys()
            .copied()
            .filter(|id| shutdown || !self.heap.is_live(*id))
            .collect();
        ids.sort_by_key(|id| {
            std::cmp::Reverse(self.heap.object_display_handle(*id).unwrap_or_default())
        });
        for id in ids {
            if let Some(mut g) = self.generators.remove(&id) {
                if g.result.is_none() {
                    self.gen_return(&mut g, V::Null)?
                }
            }
        }
        Ok(())
    }
    pub(in crate::execution::units) fn gen_return(&mut self, g: &mut Generator, value: V) -> R<()> {
        g.item = None;
        g.fiber_pause = None;
        g.fiber_owner = None;
        let mut result = value;
        while let Some(step) = g.stack.pop() {
            match step {
                Step::Finally(body) => {
                    if let Flow::Return(value) = self.block(&mut g.frame,&body)? {
                        result = value;
                    }
                }
                Step::FiberCall(mut child) => self.close_fiber_call(&mut child)?,
                Step::GeneratorCall(child) => self.close_generator_call(&child)?,
                Step::Delegate(Cursor::Object(_, _, _, _, activation), _)
                | Step::DelegatedExpression(Cursor::Object(_, _, _, _, activation), _) => {
                    match activation {
                        CursorActivation::Idle => {}
                        CursorActivation::Generator(child) => self.close_generator_call(&child)?,
                        CursorActivation::Iterator(child) => self.close_iterator_call(*child)?,
                    }
                }
                _ => {}
            }
        }
        g.result = Some(result);
        g.frame = Frame::default();
        g.trace_args = None;
        Ok(())
    }
}
