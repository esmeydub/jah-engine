//! Literal array construction uses the same index rules in expressions and
//! declaration initializers. Only arrays may be spread inside an initializer.
use super::*;

impl Request {
    pub(super) fn eval_constant_initializer(&mut self, frame: &mut Frame, expression: &Tokens) -> R<V> {
        let previous = std::mem::replace(&mut frame.in_constant_initializer, true);
        let result = self.eval(frame, expression);
        frame.in_constant_initializer = previous;
        result
    }

    pub(super) fn spread_literal_array(&mut self, frame: &Frame, into: &mut PhpArray, source: V) -> R<()> {
        if frame.in_constant_initializer && !matches!(source, V::Array(_)) {
            return self.raise_error("Only arrays can be unpacked in constant expression".into());
        }
        for (source_key, value) in self.unpack_values(source, "array")? {
            let key = key(&source_key)?;
            if key.as_int().is_some() {
                self.append_literal_array(into, value)?;
            } else {
                into.set(key, value).map_err(|_| "array spread")?;
            }
        }
        Ok(())
    }

    pub(super) fn append_literal_array(&mut self, array: &mut PhpArray, value: V) -> R<()> {
        match array.append(value) {
            Ok(_) => Ok(()),
            Err((crate::DataError::IndexOccupied, _)) => self.raise_error(
                "Cannot add element to the array as the next element is already occupied".into(),
            ),
            Err(_) => Err("array item capacity".into()),
        }
    }
}
