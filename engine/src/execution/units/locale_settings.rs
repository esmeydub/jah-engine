//! The Unit runtime uses the portable C locale throughout a request.
use super::*;

pub(super) fn select(arguments: &[V]) -> R<V> {
    let [V::Int(category), rest @ ..] = arguments else { return Ok(V::Bool(false)) };
    if !(0..=6).contains(category) {
        return Ok(V::Bool(false));
    }
    let choices = if let [V::Array(_)] = rest {
        values(&rest[0])?.into_iter().map(|(_, value)| value).collect()
    } else {
        rest.iter().map(V::share).collect::<Vec<_>>()
    };
    for choice in choices {
        if string(&choice).is_ok_and(|name| matches!(name.as_str(), "0" | "C" | "POSIX")) {
            return text("C");
        }
    }
    Ok(V::Bool(false))
}
