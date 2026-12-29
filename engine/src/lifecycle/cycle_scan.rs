//! Keep unreachable cycles until an explicit request boundary collects them.
//! Arrays are traversed as edges. A cycle through an array necessarily also
//! visits a heap reference cell or object handle.
use super::{Heap, HeapError, Node, ObjectId, Value};

impl Heap {
    pub(super) fn preserve_detached_cycles(
        &self,
        marked: &mut [bool],
        owned: &[(ObjectId, &Value)],
        remaining: &mut usize,
    ) -> Result<(), HeapError> {
        charge(remaining, self.slots.len())?;
        let mut outgoing = Vec::new();
        outgoing.try_reserve_exact(self.slots.len()).map_err(|_| HeapError::Allocation)?;
        outgoing.resize_with(self.slots.len(), Vec::new);
        let mut incoming = vec![0usize; self.slots.len()];
        let mut detached = Vec::new();
        for (index, slot) in self.slots.iter().enumerate() {
            let Some(node) = slot.node.as_ref().filter(|_| !marked[index]) else { continue };
            let mut visit = |value| self.add_cycle_edges(value, marked, &mut outgoing[index], &mut incoming, remaining);
            match node {
                Node::Object { fields, .. } => {
                    for (_, field) in fields {
                        visit(field)?;
                    }
                }
                Node::Closure { captures, .. } => {
                    for (_, captured) in captures {
                        visit(captured)?;
                    }
                }
                Node::Reference(cell) => visit(&cell.payload)?,
                Node::Throwable(value) => {
                    if let Some(id) = value.previous {
                        visit(&Value::Object(id))?;
                    }
                }
                Node::Root(_) => continue,
            }
            detached.try_reserve(1).map_err(|_| HeapError::Allocation)?;
            detached.push(index);
        }
        for &(owner, value) in owned {
            charge(remaining, 1)?;
            let index = owner.0.index();
            if self.is_live(owner) && !marked[index] {
                self.add_cycle_edges(value, marked, &mut outgoing[index], &mut incoming, remaining)?;
            }
        }
        let mut ready = detached.iter().copied().filter(|&i| incoming[i] == 0).collect::<Vec<_>>();
        while let Some(index) = ready.pop() {
            charge(remaining, outgoing[index].len().saturating_add(1))?;
            for &next in &outgoing[index] {
                incoming[next] -= 1;
                if incoming[next] == 0 {
                    ready.push(next);
                }
            }
        }
        for index in detached {
            marked[index] = incoming[index] != 0;
        }
        Ok(())
    }

    fn add_cycle_edges(
        &self, value: &Value, marked: &[bool], edges: &mut Vec<usize>,
        incoming: &mut [usize], remaining: &mut usize,
    ) -> Result<(), HeapError> {
        let mut pending = vec![value];
        while let Some(value) = pending.pop() {
            charge(remaining, 1)?;
            if let Some((id, _)) = self.typed_node(value)? {
                let index = id.index();
                if !marked[index] {
                    edges.try_reserve(1).map_err(|_| HeapError::Allocation)?;
                    edges.push(index);
                    incoming[index] = incoming[index].checked_add(1).ok_or(HeapError::WorkLimit)?;
                }
            } else if let Value::Array(array) = value {
                if !array.has_identity_edges() {
                    continue;
                }
                if array.len() > remaining.saturating_sub(pending.len()) {
                    return Err(HeapError::WorkLimit);
                }
                pending.try_reserve(array.len()).map_err(|_| HeapError::Allocation)?;
                pending.extend((0..array.len()).filter_map(|i| array.value_at(i)));
            }
        }
        Ok(())
    }
}

fn charge(remaining: &mut usize, work: usize) -> Result<(), HeapError> {
    *remaining = remaining.checked_sub(work).ok_or(HeapError::WorkLimit)?;
    Ok(())
}
