//! Scalar expression operations with request-local PHP diagnostics.
use super::*;
use super::super::{Error, UnaryOp, arithmetic_coercion, exceptions::ArithmeticFault};

fn operator(op: &str) -> Option<Op> {
    Some(match op {
        "." => Op::Concat,
        "+" => Op::Add,
        "-" => Op::Sub,
        "*" => Op::Mul,
        "/" => Op::Div,
        "**" => Op::Pow,
        "^" => Op::BitXor,
        "<=>" => Op::Spaceship,
        "%" => Op::Mod,
        "<<" => Op::ShiftLeft,
        ">>" => Op::ShiftRight,
        "&" => Op::BitAnd,
        "|" => Op::BitOr,
        "==" => Op::LooseEq,
        "!=" | "<>" => Op::LooseNe,
        "===" => Op::StrictEq,
        "!==" => Op::StrictNe,
        ">=" => Op::GreaterEq,
        "<=" => Op::LessEq,
        "<" => Op::Less,
        ">" => Op::Greater,
        _ => return None,
    })
}
pub(super) fn binary(op: &str, left: &V, right: &V) -> R<V> {
    let operation = operator(op).ok_or_else(|| format!("operator {op}"))?;
    super::super::binary(operation, left, right, OUTPUT_LIMIT)
        .map_err(|e| format!("operation {op} {e:?}"))
}

impl Request {
    pub(super) fn binary_value(&mut self, frame: &Frame, spelling: &str, left: &V, right: &V) -> R<V> {
        let op = operator(spelling).ok_or_else(|| format!("operator {spelling}"))?;
        use super::super::strict_array;
        if strict_array::applies(op, left, right) && strict_array::carries_identity(left, right) {
            return match strict_array::compare_references(op, left, right, &self.heap, &mut self.work) {
                Ok(value) => Ok(value),
                Err(strict_array::ReferenceComparison::Recursive) => self.raise_error(
                    "Nesting level too deep - recursive dependency?".into(),
                ),
                Err(strict_array::ReferenceComparison::Engine(error)) => Err(format!("array comparison {error:?}")),
            };
        }
        let result = super::super::binary(op, left, right, OUTPUT_LIMIT);
        let result = match result {
            Err(Error::UnsupportedOperands) if op.arithmetic_symbol().is_some()
                && matches!(op, Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Pow)
                && (matches!(left, V::Bytes(_)) || matches!(right, V::Bytes(_))) =>
            {
                self.charge_numeric_text(left)?;
                self.charge_numeric_text(right)?;
                let a = self.numeric_operand(frame, left)?;
                let b = self.numeric_operand(frame, right)?;
                match (a, b) {
                    (Some(a), Some(b)) => super::super::binary(op, &a, &b, OUTPUT_LIMIT),
                    _ => Err(Error::UnsupportedOperands),
                }
            }
            ordinary => ordinary,
        };
        match result {
            Ok(value) => Ok(value),
            Err(Error::UnsupportedValue | Error::UnsupportedOperands) if op.arithmetic_symbol().is_some() => {
                let left = self.value_type(left)?;
                let right = self.value_type(right)?;
                self.native_exception("TypeError", format!("Unsupported operand types: {left} {spelling} {right}"))
            }
            Err(error) => self.arithmetic_error(error),
        }
    }

    pub(super) fn unary_number(&mut self, frame: &Frame, spelling: &str, value: &V) -> R<V> {
        let op = match spelling {
            "+" => UnaryOp::Plus,
            "-" => UnaryOp::Minus,
            "~" => UnaryOp::BitNot,
            _ => return Err("unary numeric operator".into()),
        };
        let result = super::super::unary(op, value, OUTPUT_LIMIT);
        let result = match result {
            Err(Error::UnsupportedOperands) if spelling != "~" && matches!(value, V::Bytes(_)) => {
                self.charge_numeric_text(value)?;
                match self.numeric_operand(frame, value)? {
                    Some(converted) => super::super::unary(op, &converted, OUTPUT_LIMIT),
                    None => Err(Error::UnsupportedOperands),
                }
            }
            ordinary => ordinary,
        };
        match result {
            Ok(value) => Ok(value),
            Err(Error::UnsupportedValue | Error::UnsupportedOperands) => {
                let label = self.value_type(value)?;
                if spelling == "~" {
                    self.native_exception("TypeError", format!("Cannot perform bitwise not on {label}"))
                } else {
                    self.native_exception("TypeError", format!("Unsupported operand types: {label} * int"))
                }
            }
            Err(error) => self.arithmetic_error(error),
        }
    }

    pub(super) fn native_intdiv(&mut self, frame: &Frame, args: &[V], line: Option<u32>) -> R<V> {
        if args.len() != 2 {
            return self.native_exception("ArgumentCountError", format!("intdiv() expects exactly 2 arguments, {} given", args.len()));
        }
        let mut converted = [0; 2];
        for (index, value) in args.iter().enumerate() {
            let parameter = if index == 0 { "num1" } else { "num2" };
            let strict = self.call_trace.scope_strict(&frame.ctx);
            converted[index] = if let V::Int(number) = value {
                *number
            } else if !strict && matches!(value, V::Null) {
                self.unit_deprecation_at(frame, line, &format!(
                    "intdiv(): Passing null to parameter #{} (${parameter}) of type int is deprecated", index + 1,
                ))?;
                0
            } else if !strict {
                if let Ok(number) = super::super::integer_coercion::parameter(value, OUTPUT_LIMIT) {
                    number
                } else if let Ok(super::super::Number::Float(number)) = arithmetic_coercion::number(value, OUTPUT_LIMIT) {
                    if !(-9223372036854775808.0..9223372036854775808.0).contains(&number) {
                        return self.intdiv_argument_error(index, parameter, value);
                    }
                    let argument = match value {
                        V::Bytes(_) => format!("float-string \"{}\"", string(value)?),
                        _ => format!("float {}", string(value)?),
                    };
                    self.unit_deprecation_at(frame, line, &format!(
                        "Implicit conversion from {argument} to int loses precision",
                    ))?;
                    number as i64
                } else {
                    return self.intdiv_argument_error(index, parameter, value);
                }
            } else {
                return self.intdiv_argument_error(index, parameter, value);
            };
        }
        let [left, right] = converted;
        if right == 0 {
            return self.arithmetic_error(Error::DivisionByZero);
        }
        match left.checked_div(right) {
            Some(value) => Ok(V::Int(value)),
            None => self.arithmetic_error(Error::IntegerDivisionOverflow),
        }
    }

    fn intdiv_argument_error(&mut self, index: usize, parameter: &str, value: &V) -> R<V> {
        let actual = self.value_type(value)?;
        self.native_exception("TypeError", format!(
            "intdiv(): Argument #{} (${parameter}) must be of type int, {actual} given", index + 1,
        ))
    }

    fn charge_numeric_text(&mut self, value: &V) -> R<()> {
        if let V::Bytes(bytes) = value {
            self.work = self.work.checked_sub(bytes.len()).ok_or("numeric string work limit")?;
        }
        Ok(())
    }

    fn numeric_operand(&mut self, frame: &Frame, value: &V) -> R<Option<V>> {
        let mut warning = false;
        let classified = arithmetic_coercion::diagnostic_operand(value, OUTPUT_LIMIT, || {
            warning = true;
            Ok(())
        });
        if warning {
            self.unit_warning(frame, None, "A non-numeric value encountered")?;
        }
        match classified {
            Ok(value) => Ok(Some(value)),
            Err(Error::UnsupportedOperands) => Ok(None),
            Err(error) => Err(format!("numeric conversion {error:?}")),
        }
    }

    fn arithmetic_error(&mut self, error: Error) -> R<V> {
        if let Some(fault) = ArithmeticFault::from_error(error) {
            return self.native_exception(fault.class().name(), fault.message().into());
        }
        Err(format!("arithmetic {error:?}"))
    }
}
