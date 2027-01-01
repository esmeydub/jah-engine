//! Only the statement interpreter currently carries a complete request root set.
use super::*;

pub(super) fn mentions_collection(code: &Tokens) -> bool {
    code.iter().enumerate().any(|(index, token)| {
        token.s().trim_start_matches('\\').eq_ignore_ascii_case("gc_collect_cycles")
            && s(code, index + 1) == "("
            && index.checked_sub(1).is_none_or(|previous| !matches!(s(code, previous), "->" | "?->" | "::" | "function"))
            || !token.body().is_empty() && mentions_collection(token.body())
    })
}

impl Request {
    pub(in crate::execution::units) fn explicit_collection_depth(&self) -> usize {
        self.explicit_collection_depth.unwrap_or(self.collect_at)
    }

    // The caller guarantees that the block has no suspended operand storage.
    pub(in crate::execution::units) fn rooted_block(&mut self, frame: &mut Frame, body: &Tokens) -> R<Flow> {
        if !self.observes_collection || self.depth != self.explicit_collection_depth() {
            return self.block(frame, body);
        }
        let previous = self.explicit_collection_depth.replace(self.depth + 1);
        let result = self.block(frame, body);
        self.explicit_collection_depth = previous;
        result
    }

    pub(super) fn block_with_cursor(
        &mut self, frame: &mut Frame, body: &Tokens, cursor: &generators::Cursor,
    ) -> R<Flow> {
        if !self.observes_collection || self.depth != self.explicit_collection_depth() {
            return self.block(frame, body);
        }
        let mut roots = Vec::new();
        cursor.roots(&mut roots);
        let old_len = self.explicit_collection_values.len();
        self.add_explicit_roots(roots)?;
        let result = self.rooted_block(frame, body);
        self.explicit_collection_values.truncate(old_len);
        result
    }

    pub(super) fn with_allocation_root<T>(
        &mut self, object: ObjectId, evaluate: impl FnOnce(&mut Self) -> R<T>,
    ) -> R<T> {
        let previous = self.explicit_collection_values.len();
        self.add_explicit_roots([&V::Object(object)])?;
        let result = evaluate(self);
        self.explicit_collection_values.truncate(previous);
        result
    }

    pub(super) fn call_rooted_closure(
        &mut self, frame: &Frame, closure: &V, function: Rc<Function>,
        arguments: call_arguments::Arguments, capture: bool,
    ) -> R<V> {
        let old_len = self.explicit_collection_values.len();
        self.add_explicit_roots([closure])?;
        let result = self.call_rooted_function(frame, function, arguments, capture);
        self.explicit_collection_values.truncate(old_len);
        result
    }

    pub(super) fn function_body_with_parent(
        &mut self, frame: &mut Frame, tokens: &Tokens, parent: &Frame,
    ) -> R<Flow> {
        let roots = parent.vars.values().chain(parent.args.iter()).chain(parent.declared_constants.values());
        let old_len = self.explicit_collection_values.len();
        self.add_explicit_roots(roots)?;
        let previous = self.explicit_collection_depth.replace(self.depth + 1);
        let result = self.block(frame, tokens);
        self.explicit_collection_depth = previous;
        self.explicit_collection_values.truncate(old_len);
        result
    }

    fn add_explicit_roots<'a>(&mut self, values: impl IntoIterator<Item = &'a V>) -> R<()> {
        let old_len = self.explicit_collection_values.len();
        for value in values {
            let Some(work) = self.work.checked_sub(1) else {
                self.explicit_collection_values.truncate(old_len);
                return Err("collection root work".into());
            };
            self.work = work;
            if !matches!(value, V::Object(_) | V::Reference(_) | V::Array(_)) {
                continue;
            }
            if self.explicit_collection_values.try_reserve(1).is_err() {
                self.explicit_collection_values.truncate(old_len);
                return Err("collection root capacity".into());
            }
            self.explicit_collection_values.push(value.share());
        }
        Ok(())
    }

    // A child expression can collect only if the outer expression was rooted
    // and all operands still live across this call are supplied by the caller.
    pub(super) fn rooted_eval(
        &mut self, frame: &mut Frame, tokens: &Tokens, temporaries: &[V],
    ) -> R<V> {
        if !self.observes_collection || self.depth != self.explicit_collection_depth() + 1 {
            return self.eval(frame, tokens);
        }
        let old_len = self.explicit_collection_values.len();
        self.add_explicit_roots(temporaries)?;
        let previous = self.explicit_collection_depth.replace(self.depth);
        let result = self.eval(frame, tokens);
        self.explicit_collection_depth = previous;
        self.explicit_collection_values.truncate(old_len);
        result
    }

    pub(super) fn collection_expression(
        &mut self, frame: &Frame, tokens: &Tokens,
    ) -> Option<R<V>> {
        let [function, group] = tokens else { return None };
        let name = function.s();
        if !name.trim_start_matches('\\').eq_ignore_ascii_case("gc_collect_cycles")
            || group.s() != "(" || !group.body().is_empty()
            || self.function_at(&frame.ctx, name).is_some()
        {
            return None;
        }
        let mut count = 0usize;
        Some(self.collect_explicit(frame, Some(&mut count)).and_then(|()| {
            i64::try_from(count).map(V::Int).map_err(|_| "cycle count out of range".into())
        }))
    }

    pub(super) fn collect_explicit(&mut self, frame: &Frame, count: Option<&mut usize>) -> R<()> {
        // Finalizers may call gc_collect_cycles while the outer pass owns the
        // roots and sweep. PHP reports zero for that reentrant call.
        if self.explicit_collection_running {
            if let Some(count) = count { *count = 0; }
            return Ok(());
        }
        self.explicit_collection_running = true;
        let result = self.collect_at_boundary(frame, false, count);
        self.explicit_collection_running = false;
        result
    }
}
