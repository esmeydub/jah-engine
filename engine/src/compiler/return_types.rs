use super::{CompileError, K, Parser, Token, err};
use crate::execution::return_types::{Atom, Builtin, ReturnType};
use crate::{ByteString, memory::reserve};

const MAX_ATOMS: usize = 32;
const MAX_TEXT: usize = 4096;

use Builtin::{Array, Bool, Callable, False, Float, Int, Mixed, Never, Null, Object, String, True, Void};

const BUILTINS: [(Builtin, &[u8]); 13] = [
    (Mixed, b"mixed"), (Void, b"void"), (Never, b"never"), (Object, b"object"),
    (Callable, b"callable"), (Array, b"array"), (String, b"string"), (Int, b"int"),
    (Float, b"float"), (Bool, b"bool"), (False, b"false"), (True, b"true"), (Null, b"null"),
];

fn builtin_name(kind: Builtin) -> &'static [u8] {
    BUILTINS.iter().find(|(candidate, _)| *candidate == kind).expect("builtin name").1
}

fn name(atom: &Atom) -> &[u8] {
    match atom { Atom::Builtin(kind) => builtin_name(*kind), Atom::Class(name) => name.as_bytes() }
}

fn equivalent(a: &Atom, b: &Atom) -> bool {
    matches!((a, b), (Atom::Class(_), Atom::Class(_)) | (Atom::Builtin(_), Atom::Builtin(_)))
        && name(a).eq_ignore_ascii_case(name(b))
}

fn diagnostic(parser: &mut Parser<'_>, pos: usize, pieces: &[&[u8]]) -> CompileError {
    parser.declaration_error(pos, false, pieces)
}

fn duplicate(parser: &mut Parser<'_>, pos: usize, atom: &Atom) -> CompileError {
    diagnostic(parser, pos, &[b"Duplicate type ", name(atom), b" is redundant"])
}

fn text_part(buffer: &mut Vec<u8>, bytes: &[u8], pos: usize) -> Result<(), CompileError> {
    reserve(buffer, bytes.len(), MAX_TEXT).map_err(|_| err(pos, "return type text capacity"))?;
    buffer.extend_from_slice(bytes);
    Ok(())
}

fn display(clauses: &[Vec<Atom>], pos: usize, limit: usize) -> Result<ByteString, CompileError> {
    let mut text = Vec::new();
    let nullable = (clauses.len() == 2 && clauses.iter().all(|clause| clause.len() == 1))
        .then(|| clauses.iter().position(|clause| matches!(clause[0], Atom::Builtin(Null))))
        .flatten();
    if let Some(index) = nullable {
        text_part(&mut text, b"?", pos)?;
        text_part(&mut text, name(&clauses[1-index][0]), pos)?;
    } else {
        for clause in clauses.iter().filter(|clause| matches!(clause[0], Atom::Class(_))) {
            if !text.is_empty() { text_part(&mut text, b"|", pos)?; }
            let parenthesized = clauses.len() > 1 && clause.len() > 1;
            if parenthesized { text_part(&mut text, b"(", pos)?; }
            for (index, atom) in clause.iter().enumerate() {
                if index > 0 { text_part(&mut text, b"&", pos)?; }
                text_part(&mut text, name(atom), pos)?;
            }
            if parenthesized { text_part(&mut text, b")", pos)?; }
        }
        for (kind, label) in BUILTINS {
            if clauses.iter().any(|clause| matches!(clause.as_slice(), [Atom::Builtin(found)] if *found == kind)) {
                if !text.is_empty() { text_part(&mut text, b"|", pos)?; }
                text_part(&mut text, label, pos)?;
            }
        }
    }
    ByteString::from_bytes(&text, limit).map_err(|_| err(pos, "return type text capacity"))
}

fn standalone(kind: Builtin) -> Option<&'static [u8]> {
    match kind {
        Mixed => Some(b"Type mixed can only be used as a standalone type"),
        Void => Some(b"Void can only be used as a standalone type"),
        Never => Some(b"never can only be used as a standalone type"),
        _ => None,
    }
}

struct Syntax<'p, 'a> {
    parser: &'p mut Parser<'a>,
    remaining: usize,
    parameter: bool,
}

impl Syntax<'_, '_> {
    fn append(&mut self, clause: &mut Vec<Atom>, atom: Atom) -> Result<(), CompileError> {
        let error = || self.parser.error("return type atom limit");
        self.remaining = self.remaining.checked_sub(1).ok_or_else(error)?;
        reserve(clause, 1, MAX_ATOMS).map_err(|_| error())?;
        clause.push(atom);
        Ok(())
    }

    fn atom(&mut self, in_intersection: bool, clause: &mut Vec<Atom>) -> Result<bool, CompileError> {
        let parser = &mut self.parser;
        let start = parser.cur().pos;
        let absolute = parser.eat(K::NamespaceSeparator);
        let token = parser.take();
        if absolute && token.pos != start + 1 {
            return Err(err(token.pos, "expected qualified return type name"));
        }
        let word = match token.k {
            K::Name(word) => word,
            K::Array => b"array",
            K::Null => b"null",
            K::True => b"true",
            K::False => b"false",
            K::Static => b"static",
            _ => return Err(err(token.pos, "expected return type")),
        };
        let mut end = token.pos + word.len();
        let mut qualified_suffix = false;
        while parser.cur().k == K::NamespaceSeparator && parser.cur().pos == end {
            parser.take();
            let part = parser.take();
            let K::Name(suffix) = part.k else { return Err(err(part.pos, "expected qualified return type name")); };
            if part.pos != end + 1 {
                return Err(err(part.pos, "expected qualified return type name"));
            }
            end = part.pos + suffix.len();
            qualified_suffix = true;
        }
        let label = if !qualified_suffix && matches!(token.k, K::Name(_)) {
            word
        } else {
            parser.source.get(token.pos..end).ok_or_else(|| err(token.pos, "return type source range"))?
        };
        let keyword = BUILTINS.iter().find_map(|&(kind, name)| label.eq_ignore_ascii_case(name).then_some(kind));
        let scoped = [b"self".as_slice(), b"parent", b"static"].into_iter().find(|name| label.eq_ignore_ascii_case(name));
        let iterable = label.eq_ignore_ascii_case(b"iterable");
        if absolute && (keyword.is_some() || iterable || scoped.is_some()) {
            return Err(diagnostic(parser, token.pos, &[b"Type declaration '", label, b"' must be unqualified"]));
        }
        if let Some(scoped) = scoped {
            if self.parameter && scoped == b"static" {
                return Err(diagnostic(parser, token.pos, &[b"Cannot use the static modifier on a parameter"]));
            }
            let Some(owner)=parser.lexical_class else {
                return Err(diagnostic(parser, token.pos, &[b"Cannot use \"", scoped, b"\" when no class scope is active"]));
            };
            if scoped==b"static" { return Err(err(token.pos,"late static return type unsupported")); }
            if in_intersection { return Err(diagnostic(parser,token.pos,&[b"Type ",scoped,b" cannot be part of an intersection type"])); }
            if scoped==b"parent" && parser.class_plans[owner].parent.is_none() {
                return Err(diagnostic(parser,token.pos,&[b"Cannot use \"parent\" when current class scope has no parent"]));
            }
        }
        if in_intersection && (keyword.is_some() || iterable) {
            let label = keyword.map_or(b"Traversable|array".as_slice(), builtin_name);
            return Err(diagnostic(parser, token.pos, &[b"Type ", label, b" cannot be part of an intersection type"]));
        }
        let atom = if let Some(kind) = keyword {
            Atom::Builtin(kind)
        } else {
            let label = if iterable { b"Traversable".as_slice() } else { label };
            Atom::Class(ByteString::from_bytes(label, parser.limits.string_bytes)
                .map_err(|_| err(token.pos, "return type name capacity"))?)
        };
        if clause.iter().any(|existing| equivalent(existing, &atom)) {
            return Err(duplicate(parser, token.pos, &atom));
        }
        self.append(clause, atom)?;
        Ok(iterable)
    }
}

fn intersection(tokens: &[Token<'_>], at: usize, parameter: bool) -> bool {
    tokens.get(at).is_some_and(|token| token.k == K::Amp)
        && !(parameter && tokens.get(at + 1).is_some_and(|token| matches!(token.k, K::Var(_) | K::Ellipsis)))
}

#[inline(never)]
fn parse_syntax(parser: &mut Parser<'_>, parameter: bool) -> Result<ReturnType, CompileError> {
    let pos = parser.cur().pos;
    let nullable = parser.eat(K::Question);
    let mut syntax = Syntax { parser, remaining: MAX_ATOMS, parameter };
    let mut clauses: Vec<Vec<Atom>> = Vec::new();
    let mut first = true;
    let mut saw_iterable = false;
    loop {
        let start = syntax.parser.cur().pos;
        let parentheses = !nullable && syntax.parser.eat(K::Lp);
        // Find whether the first atom starts an intersection without speculatively allocating it.
        let mut look = syntax.parser.at;
        let mut next = |kind| {
            if syntax.parser.ts.get(look).is_some_and(|token| token.k == kind) { look += 1; true } else { false }
        };
        next(K::NamespaceSeparator);
        look = look.saturating_add(1);
        while syntax.parser.ts.get(look).is_some_and(|token| token.k == K::NamespaceSeparator) {
            look = look.saturating_add(2);
        }
        let is_intersection = !nullable && intersection(&syntax.parser.ts, look, parameter);
        let mut clause = Vec::new();
        let iterable = syntax.atom(is_intersection, &mut clause)?;
        if nullable && (syntax.parser.cur().k == K::BitOr || intersection(&syntax.parser.ts, syntax.parser.at, parameter)) {
            if parameter { return Err(syntax.parser.error("nullable compound parameter type unsupported")); }
            let token = if syntax.parser.cur().k == K::Amp { b"&" } else { b"|" };
            return Err(syntax.parser.declaration_error(syntax.parser.cur().pos, true,
                &[b"syntax error, unexpected token \"", token, b"\", expecting \"{\""]));
        }
        while !nullable && intersection(&syntax.parser.ts, syntax.parser.at, parameter) {
            syntax.parser.take();
            syntax.atom(true, &mut clause)?;
        }
        if parentheses {
            syntax.parser.expect(K::Rp)?;
            if clause.len() < 2 || (first && syntax.parser.cur().k != K::BitOr) {
                return Err(err(start, "intersection parentheses require a union"));
            }
        } else if is_intersection && (!first || syntax.parser.cur().k == K::BitOr) {
            return Err(err(start, "union intersections require parentheses"));
        }
        let more = !nullable && syntax.parser.eat(K::BitOr);
        if let [Atom::Builtin(kind)] = clause.as_slice() {
            if nullable && *kind == Mixed {
                return Err(diagnostic(syntax.parser, start, &[b"Type mixed cannot be marked as nullable since mixed already includes null"]));
            }
            if nullable && *kind == Null {
                return Err(diagnostic(syntax.parser, start, &[b"null cannot be marked as nullable"]));
            }
            if nullable || more || !first {
                if let Some(message) = standalone(*kind) {
                    return Err(diagnostic(syntax.parser, start, &[message]));
                }
            }
        }
        if iterable {
            saw_iterable = true;
            let mut array = Vec::new();
            syntax.append(&mut array, Atom::Builtin(Array))?;
            // Check the array component first when expanding the iterable alias.
            push_clause(syntax.parser, &mut clauses, array, start)?;
        }
        push_clause(syntax.parser, &mut clauses, clause, start)?;
        if !more { break; }
        first = false;
    }
    if nullable {
        let mut null = Vec::new();
        syntax.append(&mut null, Atom::Builtin(Null))?;
        push_clause(syntax.parser, &mut clauses, null, pos)?;
    }
    let display = display(&clauses, pos, syntax.parser.limits.string_bytes)?;
    let has = |kind| clauses.iter().any(|clause| matches!(clause.as_slice(), [Atom::Builtin(found)] if *found == kind));
    if has(Bool) {
        if has(False) { return Err(duplicate(syntax.parser, pos, &Atom::Builtin(False))); }
        if has(True) { return Err(duplicate(syntax.parser, pos, &Atom::Builtin(True))); }
    }
    if has(True) && has(False) {
        return Err(diagnostic(syntax.parser, pos, &[b"Type contains both true and false, bool must be used instead"]));
    }
    if has(Object) && clauses.iter().any(|clause| {
        clause.len() > 1 || matches!(clause.as_slice(), [Atom::Class(name)] if !saw_iterable || !name.as_bytes().eq_ignore_ascii_case(b"Traversable"))
    }) {
        return Err(diagnostic(syntax.parser, pos, &[b"Type ", display.as_bytes(), b" contains both object and a class type, which is redundant"]));
    }
    Ok(ReturnType { clauses, display })
}

fn resolve_scope(parser:&Parser<'_>, contract:&mut ReturnType)->Result<(),CompileError>{
    let scoped=contract.clauses.iter().flat_map(|clause|clause.iter()).any(|atom|matches!(atom,Atom::Class(name) if name.as_bytes().eq_ignore_ascii_case(b"self")||name.as_bytes().eq_ignore_ascii_case(b"parent")));
    if !scoped { return Ok(()); }
    // Keep compound scoped types explicit until their declaration and runtime
    // diagnostic spellings are covered. A single lexical type may be nullable.
    let nullable=contract.clauses.len()==2 && contract.clauses.iter().any(|clause|matches!(clause.as_slice(),[Atom::Builtin(Null)]));
    if !(contract.clauses.len()==1 || nullable) || contract.clauses.iter().any(|clause|clause.len()!=1) {
        return Err(parser.error("compound scoped return type unsupported"));
    }
    let owner=parser.lexical_class.ok_or_else(||parser.error("scoped return owner missing"))?;
    for clause in &mut contract.clauses {
        for atom in clause {
            if let Atom::Class(name)=atom {
                let resolved=if name.as_bytes().eq_ignore_ascii_case(b"self") {Some(owner)}
                    else if name.as_bytes().eq_ignore_ascii_case(b"parent") {parser.class_plans[owner].parent}
                    else {None};
                if let Some(index)=resolved {
                    *name=ByteString::from_bytes(parser.class_plans[index].name,parser.limits.string_bytes)
                        .map_err(|_|parser.error("scoped return name capacity"))?;
                }
            }
        }
    }
    contract.display=display(&contract.clauses,parser.cur().pos,parser.limits.string_bytes)?;
    Ok(())
}

pub(super) fn parse(parser:&mut Parser<'_>)->Result<ReturnType,CompileError>{
    let mut contract=parse_syntax(parser,false)?;
    resolve_scope(parser,&mut contract)?;
    Ok(contract)
}

pub(super) fn parse_method(parser:&mut Parser<'_>)->Result<(ReturnType,ByteString),CompileError>{
    let mut contract=parse_syntax(parser,false)?;
    let declaration=contract.display.share();
    resolve_scope(parser,&mut contract)?;
    Ok((contract,declaration))
}

/// Return and parameter annotations share a bounded DNF representation, with
/// their own declaration restrictions and a distinct reference delimiter.
pub(super) fn parse_parameter(parser: &mut Parser<'_>, declaration_pos: usize) -> Result<(ReturnType, ByteString), CompileError> {
    let pos = parser.cur().pos;
    // Keep the established scalar diagnostic anchored to its declaration even
    // when a parameter annotation is written on a later physical source line.
    if super::parameters::prefix(&parser.ts, parser.at).is_some_and(|(kind, next)|
        kind.nullable && kind.kind == crate::execution::ParameterKind::Null
            && parser.ts.get(next).is_some_and(|token| matches!(token.k, K::Var(_) | K::Ellipsis)
                || token.k == K::Amp && !intersection(&parser.ts, next, true))) {
        return Err(diagnostic(parser, declaration_pos, &[b"null cannot be marked as nullable"]));
    }
    let mut contract = parse_syntax(parser, true)?;
    for kind in [Void, Never] {
        if is_builtin(&contract, kind) {
            return Err(diagnostic(parser, pos, &[builtin_name(kind), b" cannot be used as a parameter type"]));
        }
    }
    let declaration = contract.display.share();
    resolve_scope(parser, &mut contract)?;
    Ok((contract, declaration))
}

fn push_clause(parser: &mut Parser<'_>, clauses: &mut Vec<Vec<Atom>>, clause: Vec<Atom>, pos: usize) -> Result<(), CompileError> {
    let contains = |a: &[Atom], b: &[Atom]| b.iter().all(|item| a.iter().any(|existing| equivalent(item, existing)));
    for old in clauses.iter() {
        if contains(old, &clause) || contains(&clause, old) {
            if clause.len() == 1 && old.len() == 1 { return Err(duplicate(parser, pos, &clause[0])); }
            return Err(err(pos, "redundant intersection in return type"));
        }
    }
    reserve(clauses, 1, MAX_ATOMS).map_err(|_| err(pos, "return type clause capacity"))?;
    clauses.push(clause);
    Ok(())
}

pub(super) fn accepts_null(contract: &ReturnType) -> bool {
    contract.clauses.iter().any(|clause| matches!(clause.as_slice(), [Atom::Builtin(Null | Mixed)]))
}

pub(super) fn is_builtin(contract: &ReturnType, kind: Builtin) -> bool {
    matches!(contract.clauses.as_slice(), [clause] if matches!(clause.as_slice(), [Atom::Builtin(found)] if *found == kind))
}
