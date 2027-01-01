//! Lower a scalar compound assignment in a callable when the call needs no
//! coercion, handlers, or frame-local state. All other calls use the interpreter.
use super::*;

fn local_parameter(name: &str) -> bool {
    name != "$this" && !expr::global(name) && name.strip_prefix('$').is_some_and(control::label)
}

#[derive(Clone, Copy)]
enum Operator {
    Add,
    Subtract,
    Multiply,
}

#[derive(Clone, Copy)]
enum Operand {
    Literal(i64),
    Parameter,
}

#[derive(Clone, Copy)]
pub(super) struct Plan {
    operator: Operator,
    rhs: Operand,
}

impl Plan {
    fn read(code: &Tokens) -> Option<Self> {
        let [lhs, operator, rhs, end] = code else { return None };
        if !lhs.s().starts_with('$') || end.s() != ";" {
            return None;
        }
        let operator = match operator.s() {
            "+=" => Operator::Add,
            "-=" => Operator::Subtract,
            "*=" => Operator::Multiply,
            _ => return None,
        };
        let rhs = if rhs.s().starts_with('$') {
            Operand::Parameter
        } else {
            match crate::compiler::number_literal::read(rhs.s().as_bytes())? {
                V::Int(value) => Operand::Literal(value),
                _ => return None,
            }
        };
        Some(Self { operator, rhs })
    }
}

impl Request {
    pub(super) fn try_integer_reference_update(
        &mut self, function: &Function, arguments: &call_arguments::Arguments,
    ) -> bool {
        let [reference @ V::Reference(cell), parameters @ ..] = arguments.values.as_slice() else {
            return false;
        };
        if !arguments.named.is_empty() || function.result_contract.is_some()
            || function.ctx.returns_ref || function.ctx.ticks != 0 || !function.captures.is_empty()
            || self.tracks_scoped_roots() || self.property_references.contains_key(cell)
        {
            return false;
        }
        let body = &function.body;
        let Some(plan) = body.integer_update.get_or_init(|| Plan::read(&body.code)) else {
            return false;
        };
        let slots = function.params.slots();
        if slots.len() != arguments.values.len() || slots.len() > 2
            || slots.iter().any(|slot| slot.variadic || slot.contract.is_some()
                || slot.promoted || !slot.attributes.is_empty())
        {
            return false;
        }
        let Some(first) = slots.first().filter(|slot| slot.by_reference).and_then(|slot| slot.name) else {
            return false;
        };
        let name = function.params[first].s();
        if name != body.code[0].s() || !local_parameter(name) {
            return false;
        }

        let rhs = match (plan.rhs, parameters) {
            (Operand::Literal(value), []) => value,
            (Operand::Parameter, [V::Int(value)]) if !slots[1].by_reference
                && slots[1].name.is_some_and(|index| {
                    let name = function.params[index].s();
                    name == body.code[2].s() && name != body.code[0].s()
                        && local_parameter(name)
                }) => *value,
            _ => return false,
        };

        // The ordinary path enters the block, then the assignment, then
        // each operand. Check the same budget and maximum simultaneous depth.
        let (block, expression, operand) = (body.code.len() + 1, body.code.len(), 2);
        let cost = block + expression + operand * 2;
        let peak = self.depth + 3;
        if self.work < cost || peak > UNIT_DEPTH_LIMIT || self.call_trace.check_depth().is_err() {
            return false;
        }

        let Ok(V::Int(lhs)) = self.heap.dereference(reference) else { return false };
        let next = match plan.operator {
            Operator::Add => lhs.checked_add(rhs),
            Operator::Subtract => lhs.checked_sub(rhs),
            Operator::Multiply => lhs.checked_mul(rhs),
        };
        let Some(next) = next else { return false };
        let Ok(V::Int(slot)) = self.heap.reference_value_mut(*cell) else { return false };
        *slot = next;
        self.work -= cost;
        #[cfg(feature = "transformer-lab")]
        {
            self.peak_depth = self.peak_depth.max(peak);
        }
        true
    }
}
