//! Unit slots live outside VM registers. Count visible aliases only for display.
use super::{symbols::Symbols, HashSet, Heap, Key, Map, R, V};
use crate::ReferenceId;

pub(super) fn leaf(heap: &Heap, root: &V, path: &[Key], last: Option<&Key>) -> Option<ReferenceId> {
    let mut parent = root;
    for k in path {
        let V::Array(a) = parent else { return None };
        parent = heap.dereference(a.get(k)?).ok()?;
    }
    let V::Array(a) = parent else { return None };
    if let V::Reference(id) = a.get(last?)? {
        Some(*id)
    } else {
        None
    }
}

pub(super) fn visible<'a>(
    heap: &'a Heap,
    vars: &'a Symbols,
    globals: &'a Symbols,
    statics: impl Iterator<Item = &'a V>,
    work: &mut usize,
) -> R<Map<ReferenceId, u8>> {
    let mut seen = HashSet::new();
    let mut objects = HashSet::new();
    let mut counts = Map::new();
    let mut stack: Vec<_> = vars.values().chain(globals.values()).chain(statics).collect();
    while let Some(v) = stack.pop() {
        *work = work.checked_sub(1).ok_or("alias work")?;
        let value = if let V::Reference(id) = v {
            let count = counts.entry(*id).or_insert(0u8);
            *count = (*count + 1).min(2);
            if *count == 2 {
                continue;
            }
            heap.dereference(v).map_err(|_| "alias reference")?
        } else {
            v
        };
        if let V::Object(id) = value {
            if objects.insert(*id) {
                let (_, fields) = heap.comparison_fields(*id).map_err(|_| "alias object")?;
                if fields.len() > work.saturating_sub(stack.len()) {
                    return Err("alias limit".into());
                }
                for (_, field) in fields {
                    // The heap already counts direct property bindings. Only
                    // the field payload adds untracked nested array edges.
                    stack.push(heap.dereference(field).map_err(|_| "alias property reference")?);
                }
            }
        } else if let V::Array(a) = value {
            if a.has_identity_edges() && seen.insert(a.table_identity()) {
                if a.len() > work.saturating_sub(stack.len()) {
                    return Err("alias limit".into());
                }
                for i in 0..a.len() {
                    stack.push(a.entry(i).ok_or("alias index")?.1);
                }
            }
        }
    }
    Ok(counts)
}
