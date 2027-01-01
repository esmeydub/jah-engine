//! Closure comparison uses callable identity and binding, independent of debug fields.
use super::*;

impl Request {
    pub(super) fn same_closure(&self, left: ObjectId, right: ObjectId) -> bool {
        if let (Some(left), Some(right)) = (self.closures.get(&left), self.closures.get(&right)) {
            if !(left.ctx.function_closure || left.ctx.method_closure)
                || !(right.ctx.function_closure || right.ctx.method_closure)
            {
                return false;
            }
            let receiver = |function: &Function| match function.captures.get("$this") {
                Some(V::Object(object)) => Some(*object),
                _ => None,
            };
            return Rc::ptr_eq(&left.body.code, &right.body.code)
                && left.ctx.class.eq_ignore_ascii_case(&right.ctx.class)
                && left.ctx.called.eq_ignore_ascii_case(&right.ctx.called)
                && left.ctx.alias_name == right.ctx.alias_name
                && receiver(left) == receiver(right);
        }
        if let (Some((_, left)), Some((_, right))) =
            (self.named_callbacks.get(&left), self.named_callbacks.get(&right))
        {
            return left.trim_start_matches('\\').eq_ignore_ascii_case(right.trim_start_matches('\\'));
        }
        if let (Some(left), Some(right)) = (self.trampolines.get(&left), self.trampolines.get(&right)) {
            return left.method == right.method
                && left.class.eq_ignore_ascii_case(&right.class)
                && match (&left.target, &right.target) {
                    (V::Object(left), V::Object(right)) => left == right,
                    (V::Bytes(left), V::Bytes(right)) => left.as_bytes().eq_ignore_ascii_case(right.as_bytes()),
                    _ => false,
                };
        }
        false
    }
}
