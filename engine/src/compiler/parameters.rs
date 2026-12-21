//! The signature scan and body compiler agree on the supported parameter prefix.
use super::{CompileError, K, Parser, Token, err};
use crate::{execution::{ParameterKind, ParameterType, return_types::{Atom, Builtin, ReturnType}}, Value};

pub(super) fn prefix(tokens: &[Token<'_>], start: usize) -> Option<(ParameterType, usize)> {
    let nullable = tokens.get(start)?.k == K::Question;
    let position = start + usize::from(nullable);
    let kind = match tokens.get(position)?.k {
        K::Null => ParameterKind::Null,
        K::Name(name) if name.eq_ignore_ascii_case(b"int") => ParameterKind::Int,
        K::Name(name) if name.eq_ignore_ascii_case(b"float") => ParameterKind::Float,
        K::Name(name) if name.eq_ignore_ascii_case(b"string") => ParameterKind::String,
        K::Name(name) if name.eq_ignore_ascii_case(b"bool") => ParameterKind::Bool,
        _ => return None,
    };
    Some((ParameterType { kind, nullable }, position + 1))
}

/// Token-only declaration scan. The full type parser owns all semantic checks.
/// An ampersand immediately before a variable or ellipsis is the reference
/// delimiter, whereas an ampersand before a name belongs to an intersection.
pub(super) fn scan_prefix(tokens: &[Token<'_>], start: usize) -> Option<usize> {
    let mut at = start;
    let mut parentheses = 0usize;
    loop {
        let kind = tokens.get(at)?.k;
        if matches!(kind, K::Var(_) | K::Ellipsis)
            || kind == K::Amp && tokens.get(at + 1).is_some_and(|next| matches!(next.k, K::Var(_) | K::Ellipsis)) {
            return (at != start && parentheses == 0).then_some(at);
        }
        // Type syntax already has a smaller semantic atom limit. Bound this
        // preliminary scan independently, including qualified name tokens.
        if at - start >= 256 { return None; }
        match kind {
            K::Name(_) | K::Array | K::Null | K::True | K::False | K::Static
            | K::Question | K::Namespace | K::NamespaceSeparator | K::Amp | K::BitOr => {},
            K::Lp => parentheses += 1,
            K::Rp if parentheses != 0 => parentheses -= 1,
            _ => return None,
        }
        at += 1;
    }
}

/// Preserve the established scalar/reference instruction and its public IR
/// contract. General parameter types never widen the property type domain.
pub(super) fn scalar(contract: &ReturnType) -> Option<ParameterType> {
    let nullable = contract.clauses.len() == 2
        && contract.clauses.iter().any(|clause| matches!(clause.as_slice(), [Atom::Builtin(Builtin::Null)]));
    if contract.clauses.len() != 1 && !nullable { return None; }
    let clause = contract.clauses.iter().find(|clause| !nullable
        || !matches!(clause.as_slice(), [Atom::Builtin(Builtin::Null)]))?;
    let [Atom::Builtin(kind)] = clause.as_slice() else { return None; };
    let kind = match kind {
        Builtin::Int => ParameterKind::Int,
        Builtin::Float => ParameterKind::Float,
        Builtin::String => ParameterKind::String,
        Builtin::Bool => ParameterKind::Bool,
        Builtin::Null => ParameterKind::Null,
        _ => return None,
    };
    Some(ParameterType { kind, nullable })
}

pub(super) fn accepts_default(contract: &ReturnType, value: &Value) -> bool {
    contract.clauses.iter().any(|clause| {
        let [Atom::Builtin(kind)] = clause.as_slice() else { return false; };
        match (kind, value) {
            (Builtin::Mixed, _) => true,
            (Builtin::Null, Value::Null) | (Builtin::Int, Value::Int(_))
            | (Builtin::Float, Value::Int(_) | Value::Float(_))
            | (Builtin::String, Value::Bytes(_)) | (Builtin::Bool, Value::Bool(_))
            | (Builtin::True, Value::Bool(true)) | (Builtin::False, Value::Bool(false)) => true,
            _ => false,
        }
    })
}

pub(super) fn validate_default(parser: &mut Parser<'_>, contract: &ReturnType,
    value: &Value, name: &[u8], declaration_pos: usize, parameter_pos: usize) -> Result<(), CompileError> {
    if accepts_default(contract, value) { return Ok(()); }
    if matches!(value, Value::Null) { return Err(err(parameter_pos, "implicit nullable parameter unsupported")); }
    Err(parser.declaration_error(declaration_pos, false,
        &[b"Cannot use ", default_kind(value), b" as default value for parameter $", name,
            b" of type ", contract.display.as_bytes()]))
}

pub(super) fn metadata_cost(contract: &ReturnType, signature_bytes: usize, pos: usize) -> Result<usize, CompileError> {
    let error = || err(pos, "parameter type metadata limit");
    let initial = 32usize.checked_add(contract.display.len()).and_then(|n| n.checked_add(signature_bytes)).ok_or_else(error)?;
    contract.clauses.iter().try_fold(initial, |cost, clause| {
        clause.iter().try_fold(cost.checked_add(24).ok_or_else(error)?, |cost, atom| {
            cost.checked_add(24 + match atom { Atom::Class(name) => name.len(), Atom::Builtin(_) => 0 }).ok_or_else(error)
        })
    })
}

pub(super) fn default_kind(value: &Value) -> &[u8] {
    match value {
        Value::Null => b"null",
        Value::Int(_) => b"int",
        Value::Float(_) => b"float",
        Value::Bool(_) => b"bool",
        Value::Bytes(_) => b"string",
        Value::Array(_) => b"array",
        _ => b"value",
    }
}

pub(super) fn default_end(tokens: &[Token<'_>], start: usize) -> Option<usize> {
    super::constant_expression::scan(tokens, start)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ByteString;

    fn contract(types: &[Builtin]) -> ReturnType {
        ReturnType { clauses: types.iter().map(|kind| vec![Atom::Builtin(*kind)]).collect(),
            display: ByteString::from_bytes(b"test", 4096).unwrap() }
    }

    #[test]
    fn signature_scan_distinguishes_intersections_from_reference_delimiters() {
        for source in [b"<?php int &$a".as_slice(), b"<?php ?int &$a", b"<?php A&B &$a", b"<?php (A&B)|null &$a"] {
            let (tokens, _) = super::super::lex(source).unwrap();
            let end = scan_prefix(&tokens, 0).unwrap();
            assert_eq!(tokens[end].k, K::Amp);
            assert!(matches!(tokens[end + 1].k, K::Var(_)));
        }
        let (tokens, _) = super::super::lex(b"<?php (A&B)|null ...$a").unwrap();
        assert_eq!(tokens[scan_prefix(&tokens, 0).unwrap()].k, K::Ellipsis);
        let (tokens, _) = super::super::lex(b"<?php namespace\\A $a").unwrap();
        assert!(matches!(tokens[scan_prefix(&tokens, 0).unwrap()].k, K::Var(_)));
        assert!(super::super::compile(b"<?php namespace N; class A {} function f(namespace\\A $x) {} f(new A);",
            super::super::DEFAULT_LIMITS).is_ok());
        for source in [b"<?php &$a".as_slice(), b"<?php ...$a", b"<?php $a"] {
            let (tokens, _) = super::super::lex(source).unwrap();
            assert_eq!(scan_prefix(&tokens, 0), None);
        }
    }

    #[test]
    fn scalar_lowering_keeps_general_and_literal_contracts_separate() {
        let int = scalar(&contract(&[Builtin::Null, Builtin::Int])).unwrap();
        assert_eq!(int.kind, ParameterKind::Int);
        assert!(int.nullable);
        for types in [&[Builtin::Mixed][..], &[Builtin::Array], &[Builtin::Object], &[Builtin::True], &[Builtin::Int, Builtin::Float]] {
            assert!(scalar(&contract(types)).is_none());
        }
    }

    #[test]
    fn general_defaults_use_type_inclusion_instead_of_weak_scalar_coercion() {
        let numeric = contract(&[Builtin::Int, Builtin::Float]);
        assert!(accepts_default(&numeric, &Value::Int(1)));
        assert!(accepts_default(&numeric, &Value::Float(1.5)));
        assert!(!accepts_default(&numeric, &Value::Bytes(ByteString::from_bytes(b"1", 16).unwrap())));
        assert!(!accepts_default(&numeric, &Value::Bool(true)));
        assert!(accepts_default(&contract(&[Builtin::Float]), &Value::Int(1)));
        assert!(accepts_default(&contract(&[Builtin::Null, Builtin::Object]), &Value::Null));
        assert!(!accepts_default(&contract(&[Builtin::True]), &Value::Bool(false)));
    }
}

// Aggregate storage contracts use exact checks. Keep general argument and
// return contracts on the normal type parser.
pub(super) fn property_prefix(tokens:&[Token<'_>],start:usize)->Option<(ParameterType,usize)>{
    let nullable=tokens.get(start)?.k==K::Question;
    let position=start+usize::from(nullable);
    let kind=match tokens.get(position)?.k{
        K::Array=>ParameterKind::Array,
        K::Name(n) if n.eq_ignore_ascii_case(b"object")=>ParameterKind::Object,
        K::Name(n) if n.eq_ignore_ascii_case(b"mixed")&&!nullable=>ParameterKind::Mixed,
        K::True=>ParameterKind::True,
        K::False=>ParameterKind::False,
        _=>return prefix(tokens,start),
    };
    Some((ParameterType{kind,nullable},position+1))
}
