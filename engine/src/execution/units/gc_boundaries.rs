//! Only the statement interpreter currently carries a complete request root set.
use super::*;

pub(super) fn mentions_collection(code: &Tokens) -> bool {
    code.iter().enumerate().any(|(index, token)| {
        token.s().eq_ignore_ascii_case("gc_collect_cycles")
            && s(code, index + 1) == "("
            && index.checked_sub(1).is_none_or(|previous| !matches!(s(code, previous), "->" | "?->" | "::" | "function"))
            || !token.body().is_empty() && mentions_collection(token.body())
    })
}
