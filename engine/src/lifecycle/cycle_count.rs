//! Count released compound values independently of heap reference cells.
use super::{Heap, HeapError, Node, ObjectId, Value};
use crate::array::TableIdentity;
use std::collections::HashSet;

fn charge(remaining: &mut usize, amount: usize) -> Result<(), HeapError> {
    *remaining = remaining.checked_sub(amount).ok_or(HeapError::WorkLimit)?;
    Ok(())
}

fn collect_tables<'a>(
    initial: &'a Value,
    seen: &mut HashSet<TableIdentity<'a>>,
    remaining: &mut usize,
) -> Result<(), HeapError> {
    let Value::Array(root) = initial else { return Ok(()) };
    let mut pending = vec![root];
    while let Some(array) = pending.pop() {
        charge(remaining, 1)?;
        if array.is_literal_table() || seen.contains(&array.table_identity()) {
            continue;
        }
        seen.try_reserve(1).map_err(|_| HeapError::Allocation)?;
        seen.insert(array.table_identity());
        charge(remaining, array.len())?;
        pending.try_reserve(array.len()).map_err(|_| HeapError::Allocation)?;
        pending.extend((0..array.len()).filter_map(|i| match array.value_at(i) {
            Some(Value::Array(child)) => Some(child),
            _ => None,
        }));
    }
    Ok(())
}

impl Heap {
    pub(super) fn count_collected_cycles<'a>(
        &'a self,
        marked: &[bool],
        roots: &[&'a Value],
        owned: &[(ObjectId, &'a Value)],
        remaining: &mut usize,
    ) -> Result<usize, HeapError> {
        charge(remaining, marked.len())?;
        let mut detached = Vec::new();
        detached.try_reserve_exact(marked.len()).map_err(|_| HeapError::Allocation)?;
        detached.extend_from_slice(marked);
        self.preserve_detached_cycles(&mut detached, owned, remaining)?;

        let (mut kept_tables, mut released_tables) = (HashSet::new(), HashSet::new());
        for root in roots {
            charge(remaining, 1)?;
            collect_tables(root, &mut kept_tables, remaining)?;
        }
        let mut objects = 0usize;
        charge(remaining, self.slots.len())?;
        for (index, slot) in self.slots.iter().enumerate() {
            let Some(node) = &slot.node else { continue };
            let retained = marked[index];
            let collected = !retained && detached[index];
            if !retained && !collected {
                continue;
            }
            if collected && node.is_object() {
                objects += 1;
            }
            let tables = if retained { &mut kept_tables } else { &mut released_tables };
            let mut visit = |value| {
                charge(remaining, 1)?;
                collect_tables(value, tables, remaining)
            };
            match node {
                Node::Object { fields, .. } => {
                    for (_, value) in fields { visit(value)?; }
                }
                Node::Closure { captures, .. } => {
                    for (_, value) in captures { visit(value)?; }
                }
                Node::Reference(cell) => visit(&cell.payload)?,
                Node::Root(root) => visit(root)?,
                Node::Throwable(_) => {}
            }
        }
        for &(owner, value) in owned {
            charge(remaining, 1)?;
            if !self.is_live(owner) { continue }
            let index = owner.0.index();
            if marked[index] {
                collect_tables(value, &mut kept_tables, remaining)?;
            } else if detached[index] {
                collect_tables(value, &mut released_tables, remaining)?;
            }
        }
        charge(remaining, released_tables.len())?;
        Ok(objects + released_tables.difference(&kept_tables).count())
    }
}
