//! Report a computed value in a reference-returning function without
//! evaluating its expression again.
use super::super::diagnostics;
use super::{qualify, s, Frame, Request, Tokens, OUTPUT_LIMIT, R, T, V};
impl Request {
    pub(super) fn reference_return(
        &mut self,
        frame: &mut Frame,
        token: &T,
        expression: &Tokens,
    ) -> R<V> {
        let mut expression = expression;
        while let [group] = expression {
            if group.s() != "(" {
                break;
            }
            expression = group.body();
        }
        if expression.is_empty() {
            return Ok(V::Null);
        }
        let first = s(expression, 0);
        // A pending finally can still assign a local before the caller reads it.
        if expression.len() == 1 && first.starts_with('$') {
            return self.bind_argument(frame, expression);
        }
        if !frame.capture_return_reference {
            let result = self.eval(frame, expression)?;
            self.reference_notice(frame, token, expression)?;
            return Ok(result);
        }
        if let [receiver @ .., scope, field] = expression {
            if !receiver.is_empty() && scope.s() == "::" && field.s().starts_with('$') {
                return self.bind_argument(frame, expression);
            }
        }
        if first.starts_with('$')
            && (expression[1..].iter().all(|token| token.s() == "[")
                || s(expression, expression.len().saturating_sub(2)) == "->"
                || expression.last().is_some_and(|token| token.s() == "[") && s(expression, 1) == "->")
        {
            return self.bind_argument(frame, expression);
        }
        let result = self.eval_reference(frame, expression)?;
        if !matches!(result, V::Reference(_)) {
            self.reference_notice(frame, token, expression)?;
        }
        Ok(result)
    }

    pub(super) fn reference_notice(&mut self, f: &Frame, keyword: &T, expr: &Tokens) -> R<()> {
        if f.suppression != 0 || !self.settings.displays(1 << 3) || expr.is_empty() {
            return Ok(());
        }
        let mut expr = expr;
        while expr.len() == 1 && expr[0].s() == "(" {
            expr = expr[0].body()
        }
        let first = s(expr, 0);
        if first.starts_with('$')
            && (expr.len() == 1
                || expr[1..].iter().all(|t| t.s() == "[")
                || (expr.len() == 3 && s(expr, 1) == "->"))
        {
            return Ok(());
        }
        if expr.len() == 2 && s(expr, 1) == "(" {
            let local = qualify(&f.ctx.ns, first).to_ascii_lowercase();
            let Some(fun) = self
                .functions
                .get(&local)
                .or_else(|| self.functions.get(&first.to_ascii_lowercase()))
            else {
                return Ok(());
            };
            if fun.ctx.returns_ref && !fun.body.is_generator() {
                return Ok(());
            }
        } else if expr.len() == 4 && s(expr, 1) == "::" && s(expr, 3) == "(" {
            let class = if first.eq_ignore_ascii_case("parent") {
                let Some(c) = self.classes.get(&f.ctx.class.to_ascii_lowercase()) else {
                    return Ok(());
                };
                c.base.clone()
            } else {
                f.ctx.resolve(first)
            };
            let Some(fun) = self.method(&class, s(expr, 2)) else {
                return Ok(());
            };
            if fun.ctx.returns_ref && !fun.body.is_generator() {
                return Ok(());
            }
        } else if expr.iter().any(|t| matches!(t.s(), "::" | "->"))
            && !expr.iter().any(|t| t.s() == "=")
        {
            return Ok(());
        }
        let Some(line) = keyword.source_line() else {
            return Ok(());
        };
        let action: &[u8] = if keyword.s() == "yield" {
            b"yielded"
        } else {
            b"returned"
        };
        diagnostics::render_at(
            &mut self.output,
            OUTPUT_LIMIT,
            f.ctx.file.as_os_str().as_encoded_bytes(),
            line,
            b"\nNotice: ",
            &[
                b"Only variable references should be ",
                action,
                b" by reference",
            ],
        )
        .map_err(|_| "notice limit".into())
    }
}
