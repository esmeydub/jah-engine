//! Bounded tracing, ephemeron closure, finalization and sweeping.
use super::{Collection, CollectionStep, Heap, HeapError, Id, Node, ObjectId, Value};
impl Heap {
    fn push<'a>(
        &self,
        stack: &mut Vec<&'a Value>,
        value: &'a Value,
        visited: usize,
    ) -> Result<(), HeapError> {
        if stack.len() >= self.limits.work.saturating_sub(visited) {
            return Err(HeapError::WorkLimit);
        }
        stack.try_reserve(1).map_err(|_| HeapError::Allocation)?;
        stack.push(value);
        Ok(())
    }
    pub(super) fn typed_node(&self, v: &Value) -> Result<Option<(Id, &Node)>, HeapError> {
        match v {
            Value::Object(r) => match self.node(r.0)? {
                node if node.is_object() => Ok(Some((r.0, node))),
                _ => Err(HeapError::WrongKind),
            },
            Value::Reference(r) => match self.node(r.0)? {
                n @ Node::Reference(_) => Ok(Some((r.0, n))),
                _ => Err(HeapError::WrongKind),
            },
            _ => Ok(None),
        }
    }
    /// Validate direct and nested handle tokens before publishing a value.
    pub(super) fn validate(&self, value: &Value) -> Result<(), HeapError> {
        if self.limits.work == 0 {
            return Err(HeapError::WorkLimit);
        }
        if !matches!(value, Value::Array(_)) {
            self.typed_node(value)?;
            return Ok(());
        }
        let mut stack = Vec::new();
        let mut visited = 0;
        self.push(&mut stack, value, visited)?;
        while let Some(v) = stack.pop() {
            visited += 1;
            self.typed_node(v)?;
            if let Value::Array(a) = v {
                if !a.has_identity_edges() {
                    continue;
                }
                for i in 0..a.len() {
                    self.push(&mut stack, a.value_at(i).expect("array invariant"), visited)?;
                }
            }
        }
        Ok(())
    }
    fn trace(&self, external: &[&Value]) -> Result<(Vec<bool>, usize), HeapError> {
        let mut marked = Vec::new();
        marked
            .try_reserve_exact(self.slots.len())
            .map_err(|_| HeapError::Allocation)?;
        marked.resize(self.slots.len(), false);
        let mut visited = 0;
        {
            let mut stack = Vec::new();
            for (i, slot) in self.slots.iter().enumerate() {
                if let Some(Node::Root(v)) = &slot.node {
                    marked[i] = true;
                    self.push(&mut stack, v, visited)?;
                }
            }
            for &v in external {
                self.push(&mut stack, v, visited)?;
            }
            while let Some(v) = stack.pop() {
                visited += 1;
                if let Value::Array(a) = v {
                    if !a.has_identity_edges() {
                        continue;
                    }
                    for i in 0..a.len() {
                        self.push(&mut stack, a.value_at(i).expect("array invariant"), visited)?;
                    }
                }
                if let Some((id, node)) = self.typed_node(v)? {
                    if marked[id.index()] {
                        continue;
                    }
                    marked[id.index()] = true;
                    match node {
                        Node::Object { fields, .. } => {
                            for (_, v) in fields {
                                self.push(&mut stack, v, visited)?;
                            }
                        }
                        Node::Closure { captures, .. } => {
                            for (_, v) in captures {
                                self.push(&mut stack, v, visited)?;
                            }
                        }
                        Node::Throwable(data) => {
                            self.trace_throwable_causes(
                                data.previous,
                                &mut marked,
                                &mut visited,
                                stack.len(),
                            )?;
                        }
                        Node::Reference(cell) => self.push(&mut stack, &cell.payload, visited)?,
                        Node::Root(_) => return Err(HeapError::WrongKind),
                    }
                }
            }
        }
        Ok((marked, visited))
    }
    fn trace_throwable_causes(
        &self,
        mut current: Option<ObjectId>,
        marked: &mut [bool],
        visited: &mut usize,
        pending: usize,
    ) -> Result<(), HeapError> {
        // Each Throwable has at most one private cause edge. Walk it iteratively
        // without enqueuing a synthetic Value, charging the same work budget.
        while let Some(id) = current {
            if pending >= self.limits.work.saturating_sub(*visited) {
                return Err(HeapError::WorkLimit);
            }
            *visited += 1;
            let data = self.throwable(id)?.ok_or(HeapError::WrongKind)?;
            let seen = &mut marked[id.0.index()];
            if *seen {
                break;
            }
            *seen = true;
            current = data.previous;
        }
        Ok(())
    }

    // Slot order is deterministic; not a claim of PHP destructor ordering.
    pub(crate) fn unreachable_receiver(
        &self,
        roots: &[&Value],
        registered: &[(usize, ObjectId, usize)],
        work: &mut usize,
    ) -> Result<Option<usize>, HeapError> {
        *work = work
            .checked_sub(self.slots.len() + registered.len())
            .ok_or(HeapError::WorkLimit)?;
        let (marked, visited) = self.trace(roots)?;
        *work = work.checked_sub(visited).ok_or(HeapError::WorkLimit)?;
        for (i, (_, id, _)) in registered.iter().enumerate().rev() {
            if !self.is_live(*id) {
                return Err(HeapError::Stale);
            }
            if !marked[id.0.index()] {
                return Ok(Some(i));
            }
        }
        Ok(None)
    }
    fn next_finalizer(&self, marked: &[bool]) -> Option<ObjectId> {
        if self.finalizers.is_empty() {
            return None;
        }
        self.slots.iter().zip(marked).find_map(|(slot, keep)| {
            if *keep || !slot.node.as_ref().is_some_and(Node::is_object) {
                return None;
            }
            let id = ObjectId(slot.id);
            (self.finalizers.get(&id) == Some(&false)).then_some(id)
        })
    }
    fn sweep(&mut self, marked: Vec<bool>, visited: usize) -> Result<Collection, HeapError> {
        let (changes, total, visited) = self.prepare_property_release(&marked, visited)?;
        self.commit_property_links(changes, total)?;
        let mut result = Collection {
            objects: 0,
            references: 0,
            visited_values: visited,
        };
        for (i, keep) in marked.into_iter().enumerate() {
            if keep {
                continue;
            }
            match &self.slots[i].node {
                Some(node) if node.is_object() => {
                    result.objects += 1;
                    if matches!(node, Node::Throwable(_)) && !self.traces.is_empty() {
                        self.traces.remove(&ObjectId(self.slots[i].id));
                    }
                    if !self.finalizers.is_empty() {
                        let _ = self.finalizers.remove(&ObjectId(self.slots[i].id));
                    }
                }
                Some(Node::Reference(_)) => result.references += 1,
                _ => continue,
            }
            self.retire(i);
        }
        Ok(result)
    }
    /// Trace request-local object tables. A weak entry retains its payload only
    /// when both the table and the key are independently reachable. Revisit
    /// deferred edges until no newly retained payload can unlock another key.
    pub(crate) fn collect_units<'a>(
        &mut self,
        roots: Vec<&'a Value>,
        entries: Vec<(ObjectId, ObjectId, &'a Value)>,
        destructors: &[ObjectId],
        budget: usize,
    ) -> Result<(Option<ObjectId>, usize), HeapError> {
        self.collect_unit_cycles(roots, entries, &[], destructors, budget, false, None)
    }

    pub(crate) fn collect_unit_cycles<'a>(
        &mut self,
        mut roots: Vec<&'a Value>,
        mut entries: Vec<(ObjectId, ObjectId, &'a Value)>,
        owned: &[(ObjectId, &'a Value)],
        destructors: &[ObjectId],
        budget: usize,
        preserve_cycles: bool,
        count: Option<&mut usize>,
    ) -> Result<(Option<ObjectId>, usize), HeapError> {
        entries.try_reserve(owned.len()).map_err(|_| HeapError::Allocation)?;
        entries.extend(owned.iter().map(|&(owner, value)| (owner, owner, value)));
        if self.pending.is_some() {
            return Err(HeapError::FinalizerPending);
        }
        let mut work = 0usize;
        loop {
            let (mut marked, visited) = self.trace(&roots)?;
            work = work.saturating_add(visited).saturating_add(entries.len());
            if work > budget {
                return Err(HeapError::Limit);
            }
            if preserve_cycles {
                let mut remaining = budget - work;
                self.preserve_detached_cycles(&mut marked, owned, &mut remaining)?;
                work = budget - remaining;
            }
            let before = roots.len();
            entries.retain(|&(map, key, v)| {
                if self.is_live(map)
                    && self.is_live(key)
                    && marked[map.0.index()]
                    && marked[key.0.index()]
                {
                    roots.push(v);
                    false
                } else {
                    true
                }
            });
            if before != roots.len() {
                continue;
            }
            if let Some(&id) = destructors
                .iter()
                .find(|id| self.is_live(**id) && !marked[id.0.index()])
            {
                return Ok((Some(id), work));
            }
            if self.next_finalizer(&marked).is_some() {
                return Err(HeapError::FinalizationRequired);
            }
            let counted = if count.is_some() {
                let mut remaining = budget - work;
                let collected = self.count_collected_cycles(&marked, &roots, owned, &mut remaining)?;
                work = budget - remaining;
                collected
            } else {
                0
            };
            let start = self.free_display_handles.len();
            let swept = self.sweep(marked, work)?;
            if let Some(count) = count {
                *count = counted;
            }
            // A batch of unreachable objects releases descendants before
            // reusing the oldest handle in the batch. Keep the VM unchanged.
            self.free_display_handles[start..].reverse();
            return Ok((None, swept.visited_values));
        }
    }
    /// Legacy explicit GC; refuses to discard an object with a scheduled finalizer.
    pub fn collect(&mut self) -> Result<Collection, HeapError> {
        self.collect_with_roots(&[])
    }
    /// Borrow external roots only for this collection. Do not create heap root nodes,
    /// copy values, or retain their borrows during sweep. Registered roots still count.
    pub(crate) fn collect_with_roots(
        &mut self,
        external: &[&Value],
    ) -> Result<Collection, HeapError> {
        if self.pending.is_some() {
            return Err(HeapError::FinalizerPending);
        }
        let (marked, visited) = self.trace(external)?;
        if self.next_finalizer(&marked).is_some() {
            return Err(HeapError::FinalizationRequired);
        }
        self.sweep(marked, visited)
    }
    /// Yield one finalizer without sweeping any node. No borrow escapes this call.
    /// While pending, collection is blocked, but root and property operations are allowed.
    /// Once finished, re-trace before choosing the next finalizer or sweeping.
    pub fn collect_step(&mut self) -> Result<CollectionStep, HeapError> {
        if self.pending.is_some() {
            return Err(HeapError::FinalizerPending);
        }
        let (marked, visited) = self.trace(&[])?;
        if let Some(id) = self.next_finalizer(&marked) {
            self.pending = Some(id);
            return Ok(CollectionStep::Finalize(id));
        }
        Ok(CollectionStep::Complete(self.sweep(marked, visited)?))
    }
}
