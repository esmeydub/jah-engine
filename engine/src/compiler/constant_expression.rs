//! Shared bounded grammar for declaration defaults. The signature pass scans
//! the same grammar without evaluating it. The declaration and call passes
//! fold only scalar expressions using the existing execution primitives.
use super::{err, execution, integer_constant, prec, CompileError, K, Parser, SourceConstant, Token, DEPTH};
use crate::{ArrayKey, PhpArray, Value, execution::UnaryOp};

// Total logical work per compilation, including repeated default materialization.
// This is independent of execution fuel and not a physical allocator limit.
pub(super) const WORK_LIMIT: usize = 16 * 1024 * 1024;

pub(super) fn scan(tokens: &[Token<'_>], start: usize) -> Option<usize> {
    let mut c = Cursor { tokens, parser: None, at: start, work: WORK_LIMIT, property_arrays: false };
    c.expr(0, 0, false).ok()?;
    Some(c.at)
}

pub(super) fn evaluate(parser: &Parser<'_>) -> Result<(Value, usize, usize), CompileError> {
    evaluate_mode(parser, false)
}

pub(super) fn evaluate_property(parser: &Parser<'_>) -> Result<(Value, usize, usize), CompileError> {
    evaluate_mode(parser, true)
}

fn evaluate_mode(parser: &Parser<'_>, property_arrays: bool) -> Result<(Value, usize, usize), CompileError> {
    let mut c = Cursor { tokens: &parser.ts, parser: Some(parser), at: parser.at, work: parser.default_work, property_arrays };
    let value = required(c.expr(0, 0, true)?, c.position())?;
    Ok((value, c.at, c.work))
}

fn required(value: Option<Value>, pos: usize) -> Result<Value, CompileError> {
    value.ok_or_else(|| err(pos, "constant expression value missing"))
}

fn known_atom(k: K<'_>) -> bool {
    match k {
        K::Num(_) | K::Str(_, _) | K::NameLiteral(_) | K::True | K::False | K::Null => true,
        K::Name(name) => name == b"PHP_EOL" || SourceConstant::named(name).is_some() || integer_constant(name).is_some(),
        _ => false,
    }
}

fn size(value: &Value) -> usize {
    match value { Value::Bytes(bytes) => bytes.len().max(1), _ => 1 }
}

struct Cursor<'t, 'a> {
    tokens: &'t [Token<'a>],
    parser: Option<&'t Parser<'a>>,
    at: usize,
    work: usize,
    property_arrays: bool,
}

impl<'a> Cursor<'_, 'a> {
    fn token(&self) -> Token<'a> {
        self.tokens.get(self.at).copied().unwrap_or(Token { k: K::Eof, pos: self.tokens.last().map_or(0, |t| t.pos) })
    }
    fn position(&self) -> usize { self.token().pos }
    fn charge(&mut self, count: usize, pos: usize) -> Result<(), CompileError> {
        self.work = self.work.checked_sub(count).ok_or_else(|| err(pos, "constant expression work limit"))?;
        Ok(())
    }
    fn take(&mut self) -> Result<Token<'a>, CompileError> {
        let t = self.token();
        self.charge(1, t.pos)?;
        if t.k != K::Eof { self.at += 1; }
        Ok(t)
    }
    fn expect(&mut self, kind: K<'a>) -> Result<(), CompileError> {
        if self.token().k != kind { return Err(err(self.position(), "invalid constant expression delimiter")); }
        self.take()?;
        Ok(())
    }
    fn depth(&self, depth: usize) -> Result<(), CompileError> {
        if depth > DEPTH { Err(err(self.position(), "constant expression nesting limit")) } else { Ok(()) }
    }
    fn string_limit(&self, pos: usize) -> Result<usize, CompileError> {
        self.parser.map(|p| p.limits.string_bytes).ok_or_else(|| err(pos, "constant expression evaluation unavailable"))
    }
    fn atom(&mut self, t: Token<'a>, negative: bool, active: bool) -> Result<Option<Value>, CompileError> {
        if !known_atom(t.k) { return Err(err(t.pos, "unsupported scalar constant expression atom")); }
        if !active { return Ok(None); }
        let raw_size = match t.k { K::Num(b) | K::Str(b, _) | K::NameLiteral(b) | K::Name(b) => b.len(), _ => 1 };
        self.charge(raw_size, t.pos)?;
        let parser = self.parser.ok_or_else(|| err(t.pos, "constant expression evaluation unavailable"))?;
        let value = parser.default_atom(t, negative)?;
        self.charge(size(&value), t.pos)?;
        Ok(Some(value))
    }
    fn truth(&mut self, value: &Value, pos: usize) -> Result<bool, CompileError> {
        self.charge(size(value), pos)?;
        execution::truth(value).map_err(|_| err(pos, "unsupported constant truth conversion"))
    }
    fn literal_array(&mut self, delimiter: K<'a>, depth: usize, active: bool) -> Result<Option<Value>, CompileError> {
        let mut array = active.then(|| PhpArray::new(execution::ARRAY_ENTRIES));
        while self.token().k != delimiter {
            let pos = self.position();
            let first = self.expr(0, depth + 1, active)?;
            let pair = if self.token().k == K::Arrow {
                self.take()?;
                Some(self.expr(0, depth + 1, active)?)
            } else {
                None
            };
            if let Some(array) = array.as_mut() {
                self.charge(std::mem::size_of::<Value>() + std::mem::size_of::<ArrayKey>(), pos)?;
                let first = required(first, pos)?;
                if let Some(value) = pair {
                    let key = match first {
                        Value::Int(n) => ArrayKey::int(n),
                        Value::Bytes(text) => ArrayKey::bytes(text.as_bytes()),
                        Value::Bool(flag) => ArrayKey::int(i64::from(flag)),
                        Value::Null => ArrayKey::bytes(b""),
                        _ => return Err(err(pos, "unsupported property default array key")),
                    };
                    array.set(key, required(value, pos)?)
                        .map_err(|_| err(pos, "property default array capacity"))?;
                } else {
                    array.append(first).map_err(|_| err(pos, "property default array capacity"))?;
                }
            }
            if self.token().k == delimiter {
                break;
            }
            self.expect(K::Comma)?;
        }
        self.expect(delimiter)?;
        Ok(array.map(Value::Array))
    }

    fn prefix(&mut self, depth: usize, active: bool) -> Result<Option<Value>, CompileError> {
        self.depth(depth)?;
        let t = self.take()?;
        match t.k {
            K::Ls if self.property_arrays => self.literal_array(K::Rs, depth, active),
            K::Array if self.property_arrays => {
                self.expect(K::Lp)?;
                self.literal_array(K::Rp, depth, active)
            }
            K::Lp => {
                let value = self.expr(0, depth + 1, active)?;
                self.expect(K::Rp)?;
                Ok(value)
            },
            K::NamespaceSeparator => {
                let next = self.take()?;
                // Only explicitly global built-ins, not magic lexical names.
                if !matches!(next.k, K::Name(name) if name == b"PHP_EOL" || integer_constant(name).is_some()) {
                    return Err(err(next.pos, "unsupported global constant expression name"));
                }
                self.atom(next, false, active)
            },
            K::Add | K::Sub | K::BitNot | K::Not => {
                // Match the regular compiler's signed literal path, but do
                // not consume a sign before power: -2**2 is -(2**2).
                if matches!(t.k, K::Add | K::Sub) && matches!(self.token().k, K::Num(_))
                    && !self.tokens.get(self.at + 1).is_some_and(|n| n.k == K::Pow) {
                    let number = self.take()?;
                    return self.atom(number, t.k == K::Sub, active);
                }
                let operand = self.expr(if t.k == K::Not { 60 } else { 70 }, depth + 1, active)?;
                if !active { return Ok(None); }
                let operand = required(operand, t.pos)?;
                if t.k == K::Not { return Ok(Some(Value::Bool(!self.truth(&operand, t.pos)?))); }
                self.charge(size(&operand), t.pos)?;
                let op = match t.k { K::Add => UnaryOp::Plus, K::Sub => UnaryOp::Minus, _ => UnaryOp::BitNot };
                let value = execution::unary(op, &operand, self.string_limit(t.pos)?)
                    .map_err(|_| err(t.pos, "unsupported constant unary operation"))?;
                self.charge(size(&value), t.pos)?;
                Ok(Some(value))
            },
            _ => self.atom(t, false, active),
        }
    }
    fn expr(&mut self, min: u8, depth: usize, active: bool) -> Result<Option<Value>, CompileError> {
        self.depth(depth)?;
        let mut left = self.prefix(depth, active)?;
        let mut last_nonassoc = 0;
        loop {
            let t = self.token();
            let k = t.k;
            if k == K::Coalesce {
                let p = prec::COALESCE; if p < min { break; }
                self.take()?;
                let use_rhs = active && matches!(left.as_ref(), Some(Value::Null));
                let right = self.expr(p, depth + 1, use_rhs)?;
                if use_rhs { left = right; }
                last_nonassoc = 0; continue;
            }
            if k == K::Question {
                let p = prec::TERNARY; if p < min { break; }
                self.take()?;
                let short = self.token().k == K::Colon;
                if last_nonassoc == p || (last_nonassoc == prec::SHORT_TERNARY && !short) {
                    return Err(err(t.pos, "chained constant ternary requires parentheses"));
                }
                let truth = if active { self.truth(left.as_ref().ok_or_else(|| err(t.pos, "constant condition missing"))?, t.pos)? } else { false };
                let yes = if short { left.take() } else { self.expr(0, depth + 1, active && truth)? };
                self.expect(K::Colon)?;
                let no = self.expr(p + 1, depth + 1, active && !truth)?;
                left = if truth { yes } else { no };
                last_nonassoc = if short { prec::SHORT_TERNARY } else { p }; continue;
            }
            let logical = prec::logical(k);
            if logical != 0 || k == K::WordXor {
                let p = if k == K::WordXor { prec::WORD_XOR } else { logical };
                if p < min { break; }
                self.take()?;
                let a = if active { self.truth(left.as_ref().ok_or_else(|| err(t.pos, "constant condition missing"))?, t.pos)? } else { false };
                let or = matches!(k, K::Or | K::WordOr);
                let xor = k == K::WordXor;
                let use_rhs = active && (xor || if or { !a } else { a });
                let right = self.expr(p + 1, depth + 1, use_rhs)?;
                left = if active {
                    let b = if use_rhs { self.truth(&required(right, t.pos)?, t.pos)? } else { false };
                    Some(Value::Bool(if xor { a != b } else if or { a || b } else { a && b }))
                } else { None };
                last_nonassoc = 0; continue;
            }
            let Some((op,p)) = prec::binary(k) else { break; };
            if p < min { break; }
            if matches!(p, prec::EQUALITY | prec::RELATIONAL) && last_nonassoc == p {
                return Err(err(t.pos, "chained constant comparison unsupported"));
            }
            last_nonassoc = if matches!(p, prec::EQUALITY | prec::RELATIONAL) { p } else { 0 };
            self.take()?;
            let right = self.expr(if k == K::Pow { p } else { p + 1 }, depth + 1, active)?;
            if active {
                let a = required(left, t.pos)?;
                let b = required(right, t.pos)?;
                self.charge(size(&a), t.pos)?;
                self.charge(size(&b), t.pos)?;
                let value = execution::binary(op, &a, &b, self.string_limit(t.pos)?)
                    .map_err(|_| err(t.pos, "unsupported or fallible constant binary operation"))?;
                self.charge(size(&value), t.pos)?;
                left = Some(value);
            }
        }
        Ok(left)
    }
}
