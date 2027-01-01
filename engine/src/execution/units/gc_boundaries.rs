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
    // Only paths that have evaluated no earlier operands may call this helper.
    // The current frame and the request tables then cover the live object roots.
    pub(super) fn collection_expression(&mut self, frame: &Frame, tokens: &Tokens) -> Option<R<V>> {
        let [function, group] = tokens else { return None };
        let name = function.s();
        if !name.trim_start_matches('\\').eq_ignore_ascii_case("gc_collect_cycles")
            || group.s() != "(" || !group.body().is_empty()
            || self.function_at(&frame.ctx, name).is_some()
        {
            return None;
        }
        let mut count = 0usize;
        Some(self.collect_at_boundary(frame, false, Some(&mut count)).and_then(|()| {
            i64::try_from(count).map(V::Int).map_err(|_| "cycle count out of range".into())
        }))
    }
}
