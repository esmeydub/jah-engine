//! A dimension of a call result can modify a returned reference or object.
//! Value results use the usual temporary COW storage until the write completes.
use super::*;

pub(super) struct CallDimensions<'a> {
    call: &'a Tokens,
    dimensions: &'a Tokens,
}

pub(super) fn location(tokens: &Tokens) -> Option<CallDimensions<'_>> {
    let first_dimension = tokens.iter().rposition(|token| token.s() != "[")? + 1;
    let (call, dimensions) = tokens.split_at(first_dimension);
    // A single parenthesized expression is not itself a call.
    if !dimensions.is_empty() && call.len() > 1 && call.last()?.s() == "(" {
        return Some(CallDimensions { call, dimensions });
    }
    None
}

impl CallDimensions<'_> {
    pub(super) fn bind_single(
        &self, request: &mut Request, frame: &mut Frame,
    ) -> R<Option<V>> {
        let [_] = self.dimensions else { return Ok(None); };
        if let [name, _] = self.call {
            if name.s().trim_start_matches('\\').eq_ignore_ascii_case("func_get_args")
                && request.function_at(&frame.ctx, name.s()).is_none()
            {
                return request.raise_error("Cannot use temporary expression in write context".into());
            }
        }
        let root = request.eval_reference(frame, self.call)?;
        let mut keys = request.capture_array_keys(frame, self.dimensions)?;
        let key = keys.pop().ok_or("missing reference offset")?;
        let input = request.dynamic_return(root.share())?;
        let (replacement, reference) = request.materialize_offset_reference(
            frame, offsets::ReferenceOffset::Value(key), input,
        )?;
        if let (V::Reference(cell), Some(value)) = (root, replacement) {
            request.assign_tracked_reference(cell, &value)?;
        }
        Ok(Some(reference))
    }

    pub(super) fn write(
        self, request: &mut Request, frame: &mut Frame,
        value: impl FnOnce(&mut Request, &mut Frame) -> R<V>,
    ) -> R<V> {
        let mut root = request.eval_reference(frame, self.call)?;
        let path = request.capture_array_keys(frame, self.dimensions)?;
        let value = value(request, frame)?;
        if let V::Bytes(bytes) = request.dynamic_return(root.share())? {
            let [key] = path.as_slice() else {
                return request.raise_error("Cannot use string offset as an array".into());
            };
            let Some(key) = key else {
                return request.raise_error("[] operator not supported for strings".into());
            };
            let (updated, assigned) = request.write_string_offset(frame, bytes, key, value)?;
            if let (V::Reference(cell), Some(bytes)) = (root, updated) {
                request.assign_tracked_reference(cell, &V::Bytes(bytes))?;
            }
            return Ok(assigned);
        }
        request.write_array_elements(frame, &mut root, &path, &value)?;
        Ok(value)
    }
}
