//! Byte-oriented PHP string builtins with request-local state and bounded work.
use super::*;

#[derive(Default)]
pub(super) struct Tokenizer {
    input: Option<ByteString>,
    offset: usize,
}

impl Request {
    pub(super) fn strtok(&mut self, frame: &Frame, arguments: &[V], line: Option<u32>) -> R<V> {
        let delimiters = match arguments {
            [delimiters] => self.native_string_argument(frame, "strtok", "string", delimiters, line)?,
            [input, delimiters] => {
                let input = self.native_string_argument(frame, "strtok", "string", input, line)?;
                let delimiters = self.native_string_argument(frame, "strtok", "token", delimiters, line)?;
                self.tokenizer.input = Some(input);
                self.tokenizer.offset = 0;
                delimiters
            }
            _ => return self.native_exception("ArgumentCountError", format!(
                "strtok() expects between 1 and 2 arguments, {} given", arguments.len(),
            )),
        };
        let Some(input) = &self.tokenizer.input else { return Ok(V::Bool(false)); };
        let mut table = [false; 256];
        for byte in delimiters.as_bytes() {
            table[usize::from(*byte)] = true;
        }
        let remaining = &input.as_bytes()[self.tokenizer.offset..];
        let Some(start) = remaining.iter().position(|byte| !table[usize::from(*byte)]) else {
            self.tokenizer.input = None;
            self.tokenizer.offset = 0;
            return Ok(V::Bool(false));
        };
        let token = &remaining[start..];
        let end = token.iter().position(|byte| table[usize::from(*byte)]).unwrap_or(token.len());
        self.work = self.work.checked_sub(delimiters.len().saturating_add(start).saturating_add(end))
            .ok_or("tokenization work")?;
        self.tokenizer.offset = (self.tokenizer.offset + start + end + 1).min(input.len());
        let result = ByteString::from_bytes(&token[..end], OUTPUT_LIMIT).map_err(|_| "token length")?;
        Ok(V::Bytes(result))
    }

    pub(super) fn similar_text_arguments(&mut self, frame: &mut Frame, tokens: &Tokens) -> R<V> {
        let mut arguments: Vec<_> = parts(tokens).collect();
        if arguments.len() != 3 {
            let values = arguments.into_iter().map(|expr| self.eval(frame, expr)).collect::<R<Vec<_>>>()?;
            return self.similar_text(frame, &values);
        }
        let output = arguments.pop().ok_or("percent expression")?;
        let mut values = arguments.into_iter().map(|expr| self.eval(frame, expr)).collect::<R<Vec<_>>>()?;
        if super::mano_amiga::operator(output).is_some() {
            self.eval(frame, output)?;
            return self.similar_text_reference_error();
        }
        let percent = match self.bind_argument(frame, output) {
            Ok(value) => value,
            Err(error) if error == "reference argument must be addressable" => {
                return self.similar_text_reference_error();
            }
            Err(error) => return Err(error),
        };
        values.push(percent);
        self.similar_text(frame, &values)
    }

    fn similar_text_reference_error<T>(&mut self) -> R<T> {
        self.raise_error("similar_text(): Argument #3 ($percent) could not be passed by reference".into())
    }

    pub(super) fn similar_text(&mut self, frame: &Frame, arguments: &[V]) -> R<V> {
        let (first, second, percent) = match arguments {
            [first, second] => (first, second, None),
            [first, second, V::Reference(percent)] => (first, second, Some(*percent)),
            [_, _, _] => return self.similar_text_reference_error(),
            _ => return self.native_exception("ArgumentCountError", format!(
                "similar_text() expects between 2 and 3 arguments, {} given", arguments.len(),
            )),
        };
        let first = self.native_string_argument(frame, "similar_text", "string1", first, None)?;
        let second = self.native_string_argument(frame, "similar_text", "string2", second, None)?;
        let count = self.similar_bytes(first.as_bytes(), second.as_bytes())?;
        if let Some(cell) = percent {
            let length = first.len() + second.len();
            let ratio = if length == 0 { 0.0 } else { 200.0 * count as f64 / length as f64 };
            self.assign_tracked_reference(cell, &V::Float(ratio))?;
        }
        Ok(V::Int(count as i64))
    }

    fn similar_bytes(&mut self, first: &[u8], second: &[u8]) -> R<usize> {
        let mut pending = vec![(first, second)];
        let mut count = 0;
        while let Some((left, right)) = pending.pop() {
            let work = left.len().checked_mul(right.len()).ok_or("text similarity work")?;
            self.work = self.work.checked_sub(work).ok_or("text similarity work")?;
            if work == 0 { continue; }
            let mut row = vec![0; right.len() + 1];
            let mut best = (0, 0, 0);
            for (one, &byte) in left.iter().enumerate().rev() {
                for (two, &other) in right.iter().enumerate() {
                    let length = if byte == other { row[two + 1] + 1 } else { 0 };
                    row[two] = length;
                    let (longest, old_one, old_two) = best;
                    if length > longest || length == longest && (one, two) < (old_one, old_two) {
                        best = (length, one, two);
                    }
                }
            }
            let (length, one, two) = best;
            if length == 0 { continue; }
            count += length;
            if one > 0 && two > 0 { pending.push((&left[..one], &right[..two])); }
            if one + length < left.len() && two + length < right.len() {
                pending.push((&left[one + length..], &right[two + length..]));
            }
        }
        Ok(count)
    }
}
