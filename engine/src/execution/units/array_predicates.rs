//! PHP 8.4 predicate operations share the same short-circuit traversal.
use super::*;

impl Request {
    pub(super) fn array_predicate(&mut self, operation: &str, args: &[V]) -> R<V> {
        let [array, callback] = args else {
            return self.native_exception(
                "ArgumentCountError",
                format!(
                    "{operation}() expects exactly 2 arguments, {} given",
                    args.len()
                ),
            );
        };
        let V::Array(_) = array else {
            let actual = self.value_type(array)?;
            return self.native_exception(
                "TypeError",
                format!(
                    "{operation}(): Argument #1 ($array) must be of type array, {actual} given"
                ),
            );
        };
        if !self.callable(callback) {
            return self.native_exception(
                "TypeError",
                format!("{operation}(): Argument #2 ($callback) must be a valid callback"),
            );
        }
        for (key, value) in values(array)? {
            self.work = self
                .work
                .checked_sub(1)
                .ok_or("array predicate work limit")?;
            let value = self
                .heap
                .dereference(&value)
                .map_err(|_| "array predicate reference")?
                .share();
            let result = self.invoke(callback, vec![value.share(), key.share()])?;
            if yes(&result)? {
                match operation {
                    "array_find" => return Ok(value),
                    "array_find_key" => return Ok(key),
                    "array_any" => return Ok(V::Bool(true)),
                    _ => {}
                }
            } else if operation == "array_all" {
                return Ok(V::Bool(false));
            }
        }
        match operation {
            "array_any" => Ok(V::Bool(false)),
            "array_all" => Ok(V::Bool(true)),
            _ => Ok(V::Null),
        }
    }
}
