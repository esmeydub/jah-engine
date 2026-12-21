use super::{return_types::{self, Atom, Builtin, Context, ScalarCoercion}, Error, Function, Instruction, Limits, Value};

/// A source-linked parameter contract. Its DNF representation is deliberately
/// private to the compiler; raw public IR cannot manufacture source authority.
#[derive(Debug)]
pub struct GeneralParameterType {
    pub(crate) contract: return_types::ReturnType,
}

impl GeneralParameterType {
    /// Logical metadata cost, including shared text conservatively. This is
    /// the same accounting used by the compiler, not allocator/RSS accounting.
    pub(crate) fn metadata_cost(&self, limits: Limits) -> Result<usize, Error> {
        const MAX_ATOMS: usize = 32;
        const MAX_TEXT: usize = 4096;
        let contract = &self.contract;
        if contract.clauses.is_empty() || contract.display.is_empty() {
            return Err(Error::InvalidProgram);
        }
        if contract.clauses.len() > MAX_ATOMS || contract.display.len() > MAX_TEXT
            || contract.display.len() > limits.string_bytes {
            return Err(Error::ResourceLimit);
        }
        let mut atoms = 0usize;
        let mut cost = 32usize.checked_add(contract.display.len()).ok_or(Error::ResourceLimit)?;
        for clause in &contract.clauses {
            if clause.is_empty() { return Err(Error::InvalidProgram); }
            atoms = atoms.checked_add(clause.len()).ok_or(Error::ResourceLimit)?;
            if atoms > MAX_ATOMS { return Err(Error::ResourceLimit); }
            cost = cost.checked_add(24).ok_or(Error::ResourceLimit)?;
            for atom in clause {
                cost = cost.checked_add(24).ok_or(Error::ResourceLimit)?;
                match atom {
                    Atom::Builtin(Builtin::Void | Builtin::Never) => return Err(Error::InvalidProgram),
                    Atom::Builtin(Builtin::Mixed) if contract.clauses.len() != 1 => return Err(Error::InvalidProgram),
                    Atom::Builtin(_) if clause.len() != 1 => return Err(Error::InvalidProgram),
                    Atom::Builtin(_) => {},
                    Atom::Class(name) => {
                        if name.len() > MAX_TEXT || name.len() > limits.string_bytes {
                            return Err(Error::ResourceLimit);
                        }
                        if !super::classes::qualified_identifier(name.as_bytes()) {
                            return Err(Error::InvalidProgram);
                        }
                        cost = cost.checked_add(name.len()).ok_or(Error::ResourceLimit)?;
                    },
                }
            }
        }
        Ok(cost)
    }
}

pub(super) fn general_metadata(functions: &[Function], limits: Limits) -> Result<usize, Error> {
    let mut cost = 0usize;
    for instruction in functions.iter().flat_map(|function| &function.code) {
        if let Instruction::VerifyGeneralParameter { contract, .. } = instruction {
            cost = cost.checked_add(contract.metadata_cost(limits)?).ok_or(Error::ResourceLimit)?;
            if cost > super::CLASS_METADATA_LIMIT { return Err(Error::ResourceLimit); }
        }
    }
    Ok(cost)
}

pub(super) fn validate_general_source(
    functions: &[Function], bodies: &[super::trace::Body], limits: Limits,
) -> Result<(), Error> {
    general_metadata(functions, limits)?;
    for (index, function) in functions.iter().enumerate() {
        for instruction in &function.code {
            let Instruction::VerifyGeneralParameter { slot, variadic, .. } = instruction else { continue; };
            let body = bodies.get(index).ok_or(Error::InvalidProgram)?;
            if body.params != function.params || *slot >= body.params
                || *variadic != (body.variadic && *slot + 1 == body.params)
                || (body.class.is_some() && !body.is_static && (*slot == 0 || *variadic)) {
                return Err(Error::InvalidProgram);
            }
        }
    }
    Ok(())
}

/// One entry path preserves scalar by-reference semantics while the general
/// contract stays by-value. Exact matches keep the existing slot/table owner.
pub(super) enum Contract<'a> {
    Scalar(ParameterType),
    General(&'a GeneralParameterType),
}

impl Contract<'_> {
    pub(super) fn name(&self) -> &[u8] {
        match self {
            Self::Scalar(contract) => contract.name(),
            Self::General(contract) => contract.contract.display.as_bytes(),
        }
    }

    pub(super) fn matches_exactly(&self, value: &Value, context: &Context<'_>, work: &mut usize) -> Result<bool, Error> {
        match self {
            Self::Scalar(contract) => Ok(contract.matches_exactly(value)),
            Self::General(contract) => contract.contract.matches_exactly(value, context, work),
        }
    }

    pub(super) fn verify(
        &self, value: &Value, context: &Context<'_>, string_limit: usize, work: &mut usize,
        trace_work: &mut usize, output: &mut Vec<u8>, output_limit: usize,
    ) -> Result<Option<Value>, Error> {
        match self {
            Self::Scalar(contract) => contract.verify(value, context, string_limit, work, trace_work, output, output_limit),
            Self::General(contract) => contract.contract.coerce(value, context, string_limit, work, trace_work, output, output_limit),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterKind { Int, Float, String, Bool, Null, Array, Object, Mixed, True, False }

#[derive(Debug, Clone, Copy)]
pub struct ParameterType {
    pub kind: ParameterKind,
    pub nullable: bool,
}

impl ParameterType {
    pub(crate) fn name(self) -> &'static [u8] {
        match (self.kind, self.nullable) {
            (ParameterKind::Int, false) => b"int",
            (ParameterKind::Int, true) => b"?int",
            (ParameterKind::Float, false) => b"float",
            (ParameterKind::Float, true) => b"?float",
            (ParameterKind::String, false) => b"string",
            (ParameterKind::String, true) => b"?string",
            (ParameterKind::Bool, false) => b"bool",
            (ParameterKind::Bool, true) => b"?bool",
            (ParameterKind::Array, false) => b"array",
            (ParameterKind::Array, true) => b"?array",
            (ParameterKind::Object, false) => b"object",
            (ParameterKind::Object, true) => b"?object",
            (ParameterKind::Mixed,_)=>b"mixed",
            (ParameterKind::True,false)=>b"true",
            (ParameterKind::True,true)=>b"?true",
            (ParameterKind::False,false)=>b"false",
            (ParameterKind::False,true)=>b"?false",
            (ParameterKind::Null, _) => b"null",
        }
    }

    pub(super) fn matches_exactly(self, value: &Value) -> bool {
        if self.kind==ParameterKind::Mixed{return !matches!(value,Value::Undefined|Value::Reference(_))}
        match value {
            Value::Null => self.nullable || self.kind == ParameterKind::Null,
            Value::Int(_) => self.kind == ParameterKind::Int,
            Value::Float(_) => self.kind == ParameterKind::Float,
            Value::Bytes(_) => self.kind == ParameterKind::String,
            Value::Bool(b) => self.kind == ParameterKind::Bool || self.kind==if *b {ParameterKind::True}else{ParameterKind::False},
            Value::Array(_) => self.kind == ParameterKind::Array,
            Value::Object(_) => self.kind == ParameterKind::Object,
            _ => false,
        }
    }

    pub(crate) fn accepts_default(self, value: &Value) -> bool {
        self.matches_exactly(value) || (self.kind == ParameterKind::Float && matches!(value, Value::Int(_)))
    }

    pub(super) fn verify(
        self, value: &Value, context: &Context<'_>, string_limit: usize, work: &mut usize,
        trace_work: &mut usize, output: &mut Vec<u8>, output_limit: usize,
    ) -> Result<Option<Value>, Error> {
        if self.matches_exactly(value) { return Ok(Some(value.share())); }
        if matches!(self.kind,ParameterKind::Null|ParameterKind::Object|ParameterKind::Array|ParameterKind::Mixed|ParameterKind::True|ParameterKind::False) { return Ok(None); }
        return_types::coerce(
            value, ScalarCoercion { int: self.kind == ParameterKind::Int, float: self.kind == ParameterKind::Float,
                string: self.kind == ParameterKind::String, boolean: self.kind == ParameterKind::Bool },
            context, string_limit, work, trace_work, output, output_limit,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ByteString;

    fn limits() -> Limits {
        Limits { slots: 8, instructions: 64, steps: 64, string_bytes: 8192 }
    }

    fn text(value: &[u8]) -> ByteString {
        ByteString::from_bytes(value, 8192).unwrap()
    }

    fn general(clauses: Vec<Vec<Atom>>, display: &[u8]) -> GeneralParameterType {
        GeneralParameterType { contract: return_types::ReturnType { clauses, display: text(display) } }
    }

    fn entry(slot: usize, variadic: bool) -> Instruction {
        Instruction::VerifyGeneralParameter { slot, name: text(b"value"),
            contract: general(vec![vec![Atom::Builtin(Builtin::Mixed)]], b"mixed"), variadic }
    }

    #[test]
    fn general_parameter_metadata_is_closed_and_bounded() {
        assert_eq!(general(vec![vec![Atom::Builtin(Builtin::Mixed)]], b"mixed").metadata_cost(limits()), Ok(85));
        for malformed in [
            general(Vec::new(), b"mixed"),
            general(vec![Vec::new()], b"mixed"),
            general(vec![vec![Atom::Builtin(Builtin::Void)]], b"void"),
            general(vec![vec![Atom::Builtin(Builtin::Never)]], b"never"),
            general(vec![vec![Atom::Builtin(Builtin::Int), Atom::Class(text(b"A"))]], b"int&A"),
            general(vec![vec![Atom::Builtin(Builtin::Mixed)], vec![Atom::Builtin(Builtin::Null)]], b"mixed|null"),
            general(vec![vec![Atom::Class(text(b"A\\"))]], b"A\\"),
        ] {
            assert_eq!(malformed.metadata_cost(limits()), Err(Error::InvalidProgram));
        }
        let too_many = (0..33).map(|_| vec![Atom::Class(text(b"A"))]).collect();
        assert_eq!(general(too_many, b"A").metadata_cost(limits()), Err(Error::ResourceLimit));
        assert_eq!(general(vec![vec![Atom::Builtin(Builtin::Mixed)]], &[b'x'; 4097]).metadata_cost(limits()), Err(Error::ResourceLimit));
        let mut tiny = limits();
        tiny.string_bytes = 4;
        assert_eq!(general(vec![vec![Atom::Builtin(Builtin::Mixed)]], b"mixed").metadata_cost(tiny), Err(Error::ResourceLimit));
        // An unresolved class is a valid *constraint*, never an empty clause.
        assert!(general(vec![vec![Atom::Class(text(b"Absent"))]], b"Absent").metadata_cost(limits()).is_ok());
    }

    #[test]
    fn raw_ir_rejects_general_parameters_in_uncalled_and_unreachable_code() {
        use crate::execution::{execute_capturing_output, ArrayMode};
        let main = [Instruction::Const { dst: 0, value: Value::Int(1) }, Instruction::Emit { src: 0 }, Instruction::Return { src: 0 }];
        let uncalled = Function { code: vec![entry(0, false), Instruction::Return { src: 0 }], slots: 1, params: 1, ref_mask: 0 };
        let outcome = execute_capturing_output(&main, 1, &[uncalled], &[], limits(), 1024, ArrayMode::Contiguous);
        assert!(matches!(outcome.result, Err(Error::InvalidProgram)));
        assert!(outcome.output.is_empty());
        let unreachable = [Instruction::Const { dst: 0, value: Value::Int(1) }, Instruction::Emit { src: 0 }, Instruction::Return { src: 0 }, entry(0, false)];
        let outcome = execute_capturing_output(&unreachable, 1, &[], &[], limits(), 1024, ArrayMode::Segmented);
        assert!(matches!(outcome.result, Err(Error::InvalidProgram)));
        assert!(outcome.output.is_empty());
    }

    #[test]
    fn mixed_parameter_entry_prefix_preserves_order_and_reference_boundaries() {
        let scalar = || Instruction::VerifyParameter { slot: 1, name: text(b"second"),
            contract: ParameterType { kind: ParameterKind::Int, nullable: false }, variadic: false, by_ref: false };
        let valid = Function { code: vec![entry(0, false), scalar(), Instruction::Return { src: 0 }], slots: 2, params: 2, ref_mask: 0 };
        assert!(super::super::validate(&valid.code, valid.slots, limits(), &[], &[], Some(&valid), true).is_ok());
        for invalid in [
            Function { code: vec![scalar(), entry(0, false), Instruction::Return { src: 0 }], slots: 2, params: 2, ref_mask: 0 },
            Function { code: vec![entry(0, false), entry(0, false), Instruction::Return { src: 0 }], slots: 1, params: 1, ref_mask: 0 },
            Function { code: vec![Instruction::Const { dst: 1, value: Value::Null }, entry(0, false), Instruction::Return { src: 0 }], slots: 2, params: 1, ref_mask: 0 },
            Function { code: vec![entry(0, false), Instruction::Return { src: 0 }], slots: 1, params: 1, ref_mask: 1 },
            Function { code: vec![entry(0, true), Instruction::Return { src: 0 }], slots: 2, params: 2, ref_mask: 0 },
        ] {
            assert_eq!(super::super::validate(&invalid.code, invalid.slots, limits(), &[], &[], Some(&invalid), true), Err(Error::InvalidProgram));
        }
        let jump = Function { code: vec![entry(0, false), Instruction::Jump { target: 0 }, Instruction::Return { src: 0 }], slots: 1, params: 1, ref_mask: 0 };
        assert_eq!(super::super::validate(&jump.code, jump.slots, limits(), &[], &[], Some(&jump), true), Err(Error::InvalidTarget));
    }
}
