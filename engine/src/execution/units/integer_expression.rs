//! Small, effect-free integer expressions. Speculation only borrows live
//! values; types and operators outside this domain use the ordinary evaluator.
use super::*;

struct Evaluated {
    value: V,
    work: usize,
    depth: usize,
}

impl Request {
    pub(super) fn try_integer_expression(&mut self, frame: &Frame, tokens: &Tokens) -> Option<V> {
        let result = self.evaluate_integer_expression(frame, tokens, 4)?;
        let peak = self.depth + result.depth;
        if peak > UNIT_DEPTH_LIMIT {
            return None;
        }
        self.work = self.work.checked_sub(result.work)?;
        #[cfg(feature = "transformer-lab")]
        {
            self.peak_depth = self.peak_depth.max(peak);
        }
        Some(result.value)
    }

    fn evaluate_integer_expression(&self, frame: &Frame, tokens: &Tokens, limit: usize) -> Option<Evaluated> {
        let [left, operator, right] = tokens else { return None };
        let op = operator.s();
        if !matches!(op, "+" | "-" | "*" | "%" | "<" | "<=" | ">" | ">=") {
            return None;
        }
        let (a, left_work, left_depth) = self.integer_operand(frame, left, limit)?;
        let (b, right_work, right_depth) = self.integer_operand(frame, right, limit)?;
        let value = match op {
            "+" => V::Int(a.checked_add(b)?),
            "-" => V::Int(a.checked_sub(b)?),
            "*" => V::Int(a.checked_mul(b)?),
            "%" => V::Int(a.checked_rem(b)?),
            "<" => V::Bool(a < b),
            "<=" => V::Bool(a <= b),
            ">" => V::Bool(a > b),
            ">=" => V::Bool(a >= b),
            _ => return None,
        };
        Some(Evaluated { value, work: left_work + right_work, depth: left_depth.max(right_depth) })
    }

    fn integer_operand(&self, frame: &Frame, token: &T, limit: usize) -> Option<(i64, usize, usize)> {
        let word = token.s();
        if word == "(" {
            let body = token.body();
            let inner = self.evaluate_integer_expression(frame, body, limit.checked_sub(1)?)?;
            let V::Int(number) = inner.value else { return None };
            return Some((number, 2 + body.len() + 1 + inner.work, 2 + inner.depth));
        }
        let value = if word.starts_with('$') && !variable_names::indirect(word) {
            let vars = if self.uses_global_slot(frame, word) { &self.globals } else { &frame.vars };
            let V::Int(number) = self.heap.dereference(vars.get(word)?).ok()? else { return None };
            *number
        } else {
            let V::Int(number) = crate::compiler::number_literal::read(word.as_bytes())? else { return None };
            number
        };
        Some((value, 2, 1))
    }
}
