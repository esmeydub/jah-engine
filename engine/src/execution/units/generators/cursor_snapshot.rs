//! Read an already settled generator item for an internal iteration cursor.
use super::*;

impl Request {
    pub(super) fn generator_cursor_snapshot(&mut self, id: ObjectId) -> R<Option<Option<Pair>>> {
        let state = self.generators.get(&id).ok_or("generator cursor state")?;
        let completed = state.result.is_some();
        if state.fiber_owner.is_some() || (!completed && state.count == 0) {
            return Ok(None);
        }

        // These reads have the same budget and depth checks as valid(),
        // current() and key(), without removing and reinserting the frame.
        let item = state.item.as_ref().map(|(key, value)| (key.share(), value.share()));
        let reads = if item.is_some() { 3 } else { 1 };
        for _ in 0..reads {
            self.enter(1)?;
            self.depth -= 1;
            if !completed {
                self.call_trace.check_depth()?;
            }
        }
        Ok(Some(item))
    }
}
