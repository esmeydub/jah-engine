//! Bounded PHP subset frontend: scalars, flat arrays, iteration and user functions. No Zend fallback.
use crate::{ByteString, Value};
use std::path::Path;
use crate::execution::trace::{Body, ClosureIdentity, Layout, Site};
mod handlers;
mod request;
pub(crate) mod local_files;
pub(crate) mod units;
pub use local_files::link_local_files;
mod string_literal;
mod precedence;
mod classes;
mod dynamic_static;
mod exceptions;
mod temporary_lifetime;
mod return_types;
mod parameters;
mod method_contracts;
mod namespaces;
mod destructure;
mod document;
mod nullsafe;
mod alternative_control;
mod constant_expression;
mod global_constants;
use nullsafe::{Chain, AccessKind, QuietMode};
use string_literal::LiteralKind;
use execution::return_types::{Builtin, ReturnType};
// Shared static operand inventory for the closed foreach-ref verifier.
pub(crate) fn visit_instruction_slots(i:&I,visit:impl FnMut(usize)){temporary_lifetime::visit_slots(i,visit);}
use precedence as prec;
use crate::execution::{self, ArrayMode, Instruction as I, Limits, Op, UnaryOp, CastKind, Function, MAX_ARGS, MAX_FUNCTIONS};

pub const SOURCE_LIMIT: usize = 65_536;
pub const OUTPUT_LIMIT: usize = 1_048_576;
pub const DEFAULT_LIMITS: Limits = Limits { slots: 4096, instructions: 16384, steps: 10_000_000, string_bytes: 1_048_576 };
const DEPTH: usize = 48;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompileError { pub offset: usize, pub message: &'static str }

#[derive(Debug)]
pub struct SourceError {
    pub prior_deprecations: Vec<(usize, &'static [u8])>,
    pub offset: usize,
    pub message: &'static str,
    pub declaration: Option<DeclarationDiagnostic>,
}

#[derive(Debug)]
pub struct DeclarationDiagnostic {
    pub active_file: bool,
    pub parse: bool,
    pub message: ByteString,
}

#[derive(Debug)]
pub struct Program { class_defaults: bool, code: Vec<I>, slots: usize, functions: Vec<Function>, classes: Vec<execution::Class>, parents: Vec<Option<usize>>, traces: Layout, deprecations: Vec<(u32, &'static [u8])> }
impl Program {
    /// The unit interpreter retains declaration order and static defaults.
    pub fn needs_class_defaults(&self) -> bool { self.class_defaults }

    pub fn instructions(&self) -> &[I] { &self.code }
    pub fn slots(&self) -> usize { self.slots }
    pub fn run(&self, limits: Limits, output_limit: usize) -> Result<(Value, Vec<u8>), execution::Error> {
        self.run_with_array_mode(limits, output_limit, ArrayMode::Contiguous)
    }
    pub fn run_with_array_mode(&self, limits: Limits, output_limit: usize, mode: ArrayMode) -> Result<(Value, Vec<u8>), execution::Error> {
        let execution::ExecutionOutcome { result, output } =
            self.run_capturing_output(limits, output_limit, mode);
        Ok((result?, output))
    }
    /// Captures the bytes emitted before a terminal runtime error.
    pub fn run_capturing_output(
        &self, limits: Limits, output_limit: usize, mode: ArrayMode,
    ) -> execution::ExecutionOutcome {
        self.run_with_file(limits, output_limit, mode, b"", false).0
    }

    /// Run with a byte-preserving filename and optionally capture a PHP fatal diagnostic.
    pub fn run_with_file(
        &self, limits: Limits, output_limit: usize, mode: ArrayMode,
        file: &[u8], php_fatal: bool,
    ) -> (execution::ExecutionOutcome, Option<Vec<u8>>) {
        self.run_with_settings(limits, output_limit, mode, file, php_fatal, None)
    }

    /// Execute with explicitly selected PHP warning and display settings.
    pub fn run_with_settings(
        &self, limits: Limits, output_limit: usize, mode: ArrayMode,
        file: &[u8], php_fatal: bool, settings: Option<crate::ini::Settings>,
    ) -> (execution::ExecutionOutcome, Option<Vec<u8>>) {
        execution::execute_source(
            &self.code, self.slots, &self.functions, &self.classes, &self.parents, limits, output_limit, mode,
            execution::trace::Source { layout: &self.traces, file, php_fatal, settings }, &self.deprecations,
        )
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum K<'a> { Eof, Cast(CastKind), BoolCast, Silence, Function, Fn, Class, Namespace, Use, ConstKeyword, NamespaceBoundary, Extends, Implements, Interface, Abstract, Final, Readonly, Private, Protected, InstanceOf, Public, Static, Scope, New, Array, List, Match, Default, Isset, Empty, Amp, Ellipsis, Member, NullsafeMember, Name(&'a [u8]), NameLiteral(&'a [u8]), FoldedName(&'a [u8]), AliasConflict(&'a [u8],bool,usize), ConstantName(&'a [u8], Option<&'a [u8]>), Var(&'a [u8]), InlineText(&'a [u8]), Interpolated(&'a [u8], usize, LiteralKind), Num(&'a [u8]), Str(&'a [u8], LiteralKind), Document(usize), True, False, Null,
    Try, Catch, Finally, Throw, NamespaceSeparator, If, Else, ElseIf, EndIf, EndWhile, EndFor, EndForeach, EndSwitch, Switch, Case, WordAnd, WordOr, WordXor, While, Do, For, Foreach, As, Unset, Break, Continue, Return, Echo, Print, Count, Lp, Rp, Lb, Rb, Ls, Rs, Arrow, Semi, Comma, Question, Coalesce, CoalesceAssign, Colon, Assign, Inc, Dec, Update(Op), Add, Sub, Mul, Pow, Div, Mod, Dot, Less, LessEq, Greater, GreaterEq, Eq, Ne, LooseEq, LooseNe, Spaceship, Not, BitNot, BitOr, BitXor, ShiftLeft, ShiftRight, And, Or }
#[derive(Clone, Copy)]
struct Token<'a> { k: K<'a>, pos: usize }
fn err(pos: usize, message: &'static str) -> CompileError { CompileError { offset: pos, message } }
fn space(b: u8) -> bool { matches!(b, b' ' | b'\t' | b'\r' | b'\n') }
fn ident(b: u8) -> bool { b.is_ascii_alphabetic() || b == b'_' }
fn special_variable(name: &[u8]) -> bool {
    [b"GLOBALS".as_slice(), b"_SERVER", b"_GET", b"_POST", b"_FILES", b"_COOKIE", b"_SESSION", b"_REQUEST", b"_ENV", b"argc", b"argv", b"http_response_header"].contains(&name)
}
// Only canonical nonnegative integers have the original token as their string key.
fn decimal_variable(key:&[u8])->bool{
    !key.is_empty() && (key.len()==1||key[0]!=b'0') && key.iter().all(u8::is_ascii_digit) &&
        std::str::from_utf8(key).is_ok_and(|s|s.parse::<i64>().is_ok())
}
fn ident_more(b: u8) -> bool { ident(b) || b.is_ascii_digit() }
// Scan one digit group. Underscores must be strictly between valid digits.
fn digits(s:&[u8],i:&mut usize,radix:u32)->Result<usize,CompileError>{
    let start=*i;let mut count=0;
    while let Some(&b)=s.get(*i){
        if (b as char).is_digit(radix){*i+=1;count+=1;}
        else if b==b'_'{
            if *i==start || !s.get(*i+1).is_some_and(|&n|(n as char).is_digit(radix)){
                return Err(err(*i,"invalid numeric separator"));
            }
            *i+=1;
        }else{break;}
    }
    Ok(count)
}
fn explicit_radix(raw:&[u8])->Option<u32>{
    if raw.first()!=Some(&b'0'){return None;}
    match raw.get(1){Some(b'x'|b'X')=>Some(16),Some(b'b'|b'B')=>Some(2),Some(b'o'|b'O')=>Some(8),_=>None}
}
// Cast tokens are lexically distinct from ordinary parenthesized expressions.
fn cast_token(s: &[u8], start: usize) -> Option<(K<'_>,usize)> {
    let mut i=start+1;
    while matches!(s.get(i),Some(b' '|b'\t')) {i+=1;}
    let first=i;
    while s.get(i).is_some_and(u8::is_ascii_alphabetic) {i+=1;}
    let word=&s[first..i];
    let k=if word.eq_ignore_ascii_case(b"int") || word.eq_ignore_ascii_case(b"integer") {K::Cast(CastKind::Int)}
        else if word.eq_ignore_ascii_case(b"float") || word.eq_ignore_ascii_case(b"double") {K::Cast(CastKind::Float)}
        else if word.eq_ignore_ascii_case(b"string") || word.eq_ignore_ascii_case(b"binary") {K::Cast(CastKind::String)}
        else if word.eq_ignore_ascii_case(b"object"){K::Cast(CastKind::Object)}
        else if word.eq_ignore_ascii_case(b"array"){K::Cast(CastKind::Array)}
        else if word.eq_ignore_ascii_case(b"bool") || word.eq_ignore_ascii_case(b"boolean") {K::BoolCast}
        else {return None;};
    while matches!(s.get(i),Some(b' '|b'\t')) {i+=1;}
    if s.get(i)==Some(&b')') {Some((k,i+1))} else {None}
}
// The reference PHPT runner disables configurable short open tags.
fn open_tag(s: &[u8]) -> Option<(usize, bool)> {
    if s.starts_with(b"<?=") {
        Some((3, true))
    } else if s.get(..5).is_some_and(|tag| tag.eq_ignore_ascii_case(b"<?php"))
        && s.get(5).is_none_or(|&next| space(next))
    {
        Some((5, false))
    } else {
        None
    }
}

fn push_token<'a>(tokens: &mut Vec<Token<'a>>, k: K<'a>, pos: usize) -> Result<(), CompileError> {
    crate::memory::reserve(tokens, 1, SOURCE_LIMIT + 1).map_err(|_| err(pos, "token capacity"))?;
    tokens.push(Token { k, pos });
    Ok(())
}

mod diagnostics;
mod link;
fn lex(s: &[u8]) -> Result<(Vec<Token<'_>>, Vec<document::Document<'_>>), CompileError> { tokenize(s,false) }
fn tokenize(s: &[u8], inspect:bool) -> Result<(Vec<Token<'_>>, Vec<document::Document<'_>>), CompileError> {
    lex_mode(s,inspect,false)
}
fn lex_mode(s:&[u8],inspect:bool,linking:bool)->Result<(Vec<Token<'_>>,Vec<document::Document<'_>>),CompileError>{
    lex_units::<false>(s,inspect,linking)
}
// Unit trees keep the original identifiers and defer interpolation. Specialize
// that mode once so its hot token loop can omit bytecode-only classification.
fn lex_units<const UNITS: bool>(s:&[u8],inspect:bool,linking:bool)->Result<(Vec<Token<'_>>,Vec<document::Document<'_>>),CompileError>{
    let inspect = UNITS || inspect;
    let linking = UNITS || linking;
    if s.len() > if UNITS {SOURCE_LIMIT*8}else{SOURCE_LIMIT} { return Err(err(0, "source limit")); }
    let mut ts = Vec::new();
    if UNITS {
        // A hint only. push_token still enforces the original logical limit.
        let _ = ts.try_reserve_exact((s.len() / 6).min(4096));
    }
    let mut docs = Vec::new();
    let mut i = 0;
    let mut in_php = false;
    while i < s.len() {
        if !in_php {
            let opening = s[i..].iter().enumerate().find_map(|(offset, &byte)| {
                if byte != b'<' { return None; }
                let pos = i + offset;
                open_tag(&s[pos..]).map(|(width, echo)| (pos, width, echo))
            });
            let end = opening.map_or(s.len(), |(pos, _, _)| pos);
            if i < end {
                push_token(&mut ts, K::InlineText(&s[i..end]), i)?;
            }
            let Some((pos, width, echo)) = opening else { break; };
            if echo { push_token(&mut ts, K::Echo, pos)?; }
            i = pos + width;
            in_php = true;
            continue;
        }
        let pos = i;
        let c = s[i];
        if space(c) {
            i += 1;
            while i < s.len() && space(s[i]) { i += 1; }
            continue;
        }
        let tail = &s[i..];
        if tail.starts_with(b"?>") {
            push_token(&mut ts, K::Semi, pos)?;
            i += 2;
            // PHP consumes one newline immediately after its closing tag.
            i += match &s[i..] {
                [b'\r', b'\n', ..] => 2,
                [b'\r' | b'\n', ..] => 1,
                _ => 0,
            };
            in_php = false;
            continue;
        }
        if tail.starts_with(b"//") || (c == b'#' && !tail.starts_with(b"#[")) {
            i += if c == b'#' { 1 } else { 2 };
            while i < s.len() && !matches!(s[i], b'\r' | b'\n') && !s[i..].starts_with(b"?>") {
                i += 1;
            }
            continue;
        }
        if tail.starts_with(b"/*") {
            i += 2;
            while i < s.len() && !s[i..].starts_with(b"*/") { i += 1; }
            if i == s.len() { return Err(err(pos,"unterminated comment")); }
            i += 2; continue;
        }
        let k = if (inspect||linking) && tail.starts_with(b"#["){i+=2;K::Ls} else if c == b'(' {
            if let Some((k,end))=cast_token(s,i) {i=end;k} else {i+=1;K::Lp}
        } else if linking && tail.starts_with(b"${") {
            let end=tail.iter().position(|&c|c==b'}').ok_or_else(||err(pos,"unterminated variable"))?;
            let key=&tail[2..end];
            let name=if key.eq_ignore_ascii_case(b"true"){b"1".as_slice()}
                else if key.eq_ignore_ascii_case(b"false")||key.eq_ignore_ascii_case(b"null"){b"".as_slice()}
                else if UNITS && key.len()>1 && key[0]==b'$' && ident(key[1]) && key[2..].iter().copied().all(ident_more){key}
                else if decimal_variable(key){key}
                else if key.len()>=2 && matches!(key[0],39|34) && key[0]==key[key.len()-1] && key[1..key.len()-1].iter().copied().all(ident_more){
                    &key[1..key.len()-1]
                }else{return Err(err(pos,"unsupported variable name"))};
            if special_variable(name){return Err(err(pos,"special variable unsupported"))}
            i+=end+1;
            K::Var(name)
        } else if c == b'$' {
            i += 1; let start = i;
            if UNITS && s.get(i)==Some(&b'$'){i+=1;}
            if !s.get(i).is_some_and(|&b| ident(b)) { return Err(err(pos,"unsupported variable name")); }
            i += 1; while s.get(i).is_some_and(|&b| ident_more(b)) { i += 1; }
            let name = &s[start..i];
            if !inspect && special_variable(name) && !(linking && name==b"GLOBALS") {
                return Err(err(pos,"special variable unsupported"));
            }
            K::Var(name)
         } else if c.is_ascii_digit() || (c==b'.' && s.get(i+1).is_some_and(u8::is_ascii_digit)) {
            if let Some(radix)=explicit_radix(tail){
                i+=2;
                if digits(s,&mut i,radix)?==0{return Err(err(pos,"expected radix digits"));}
            }else{
                digits(s,&mut i,10)?;
                if s.get(i)==Some(&b'.'){i+=1;digits(s,&mut i,10)?;}
                if matches!(s.get(i),Some(b'e'|b'E')){
                    i+=1;if matches!(s.get(i),Some(b'+'|b'-')){i+=1;}
                    if digits(s,&mut i,10)?==0{return Err(err(pos,"expected exponent digits"));}
                }
            }
            if s.get(i).is_some_and(|&b| ident_more(b) || b==b'.'){return Err(err(i,"unsupported numeric literal"));}
            K::Num(&s[pos..i])
        } else if tail.starts_with(b"<<<") || (matches!(c, b'b' | b'B') && tail[1..].starts_with(b"<<<")) {
            if matches!(c, b'b' | b'B') { i += 1; }
            let doc = document::scan(s, &mut i, pos)?;
            crate::memory::reserve(&mut docs, 1, SOURCE_LIMIT).map_err(|_| err(pos, "document token capacity"))?;
            let index = docs.len();
            docs.push(doc);
            K::Document(index)
        } else if matches!(c, b'\'' | b'"') || (matches!(c, b'b' | b'B') && matches!(s.get(i+1), Some(b'\'' | b'"'))) {
            if matches!(c, b'b' | b'B') { i += 1; }
            let origin = i + 1;
            let (raw, double, interpolated) = if UNITS {
                // Module expressions are resolved only in the active call frame.
                let quote=s[i];
                i+=1;
                let begin=i;
                while i<s.len() && s[i]!=quote {
                    i+=if s[i]==b'\\'{2}else{1};
                }
                if i>=s.len(){return Err(err(pos,"unterminated module literal"));}
                i+=1;
                (&s[begin..i-1],quote==b'"',false)
            }else{string_literal::scan(s, &mut i, pos)?};
            let kind = if double { LiteralKind::Double } else { LiteralKind::Single };
            if interpolated { K::Interpolated(raw, origin, kind) } else { K::Str(raw, kind) }
        } else if ident(c) {
            i += 1; while s.get(i).is_some_and(|&b| ident_more(b)) { i += 1; }
            let word = &s[pos..i];
            // Unit trees preserve the spelling and classify words in the active
            // parser. Keep the slice, including for __halt_compiler below.
            if UNITS { K::Name(word) }
            else if linking && ts.last().is_some_and(|t|matches!(t.k,K::Member|K::NullsafeMember|K::Scope) && !word.eq_ignore_ascii_case(b"class")
                || t.k==K::Function && ts.iter().rev().take(4).skip(1).any(|p|matches!(p.k,K::Lb|K::Public|K::Private|K::Protected|K::Static|K::Rb))) {K::Name(word)}
            else if word.eq_ignore_ascii_case(b"true") { K::True }
            else if word.eq_ignore_ascii_case(b"false") { K::False }
            else if word.eq_ignore_ascii_case(b"null") { K::Null }
            else if word.eq_ignore_ascii_case(b"if") { K::If }
            else if word.eq_ignore_ascii_case(b"switch") { K::Switch }
            else if word.eq_ignore_ascii_case(b"case") { K::Case }
            else if word.eq_ignore_ascii_case(b"and") { K::WordAnd }
            else if word.eq_ignore_ascii_case(b"or") { K::WordOr }
            else if word.eq_ignore_ascii_case(b"xor") { K::WordXor }
            else if word.eq_ignore_ascii_case(b"else") { K::Else }
            else if word.eq_ignore_ascii_case(b"elseif") { K::ElseIf }
            else if word.eq_ignore_ascii_case(b"endif") { K::EndIf }
            else if word.eq_ignore_ascii_case(b"endwhile") { K::EndWhile }
            else if word.eq_ignore_ascii_case(b"endfor") { K::EndFor }
            else if word.eq_ignore_ascii_case(b"endforeach") { K::EndForeach }
            else if word.eq_ignore_ascii_case(b"endswitch") { K::EndSwitch }
            else if word.eq_ignore_ascii_case(b"do") { K::Do }
            else if word.eq_ignore_ascii_case(b"while") { K::While }
            else if word.eq_ignore_ascii_case(b"for") { K::For }
            else if word.eq_ignore_ascii_case(b"foreach") { K::Foreach }
            else if word.eq_ignore_ascii_case(b"as") { K::As }
            else if word.eq_ignore_ascii_case(b"unset") { K::Unset }
            else if word.eq_ignore_ascii_case(b"break") { K::Break }
            else if word.eq_ignore_ascii_case(b"continue") { K::Continue }
            else if word.eq_ignore_ascii_case(b"return") { K::Return }
            else if word.eq_ignore_ascii_case(b"echo") { K::Echo }
            else if word.eq_ignore_ascii_case(b"print") { K::Print }
            else if word.eq_ignore_ascii_case(b"count") { K::Count }
            else if word.eq_ignore_ascii_case(b"array") { K::Array }
            else if word.eq_ignore_ascii_case(b"list") { K::List }
            else if word.eq_ignore_ascii_case(b"function") { K::Function }
            else if word.eq_ignore_ascii_case(b"fn") { K::Fn }
            else if word.eq_ignore_ascii_case(b"class") { K::Class }
            else if word.eq_ignore_ascii_case(b"namespace") { K::Namespace }
            else if word.eq_ignore_ascii_case(b"use") { K::Use }
            else if word.eq_ignore_ascii_case(b"const") { K::ConstKeyword }
            else if word.eq_ignore_ascii_case(b"extends") { K::Extends }
            else if word.eq_ignore_ascii_case(b"implements") { K::Implements }
            else if word.eq_ignore_ascii_case(b"interface") { K::Interface }
            else if word.eq_ignore_ascii_case(b"abstract") { K::Abstract }
            else if word.eq_ignore_ascii_case(b"final") { K::Final }
            else if word.eq_ignore_ascii_case(b"readonly") { K::Readonly }
            else if word.eq_ignore_ascii_case(b"private") { K::Private }
            else if word.eq_ignore_ascii_case(b"protected") { K::Protected }
            else if word.eq_ignore_ascii_case(b"instanceof") { K::InstanceOf }
            else if word.eq_ignore_ascii_case(b"public") { K::Public }
            else if word.eq_ignore_ascii_case(b"static") { K::Static }
            else if word.eq_ignore_ascii_case(b"new") { K::New }
            else if word.eq_ignore_ascii_case(b"try") { K::Try }
            else if word.eq_ignore_ascii_case(b"catch") { K::Catch }
            else if word.eq_ignore_ascii_case(b"finally") { K::Finally }
            else if word.eq_ignore_ascii_case(b"throw") { K::Throw }
            else if word.eq_ignore_ascii_case(b"match") { K::Match }
            else if word.eq_ignore_ascii_case(b"default") { K::Default }
            else if word.eq_ignore_ascii_case(b"isset") { K::Isset }
            else if word.eq_ignore_ascii_case(b"empty") { K::Empty }
            else if linking && word.eq_ignore_ascii_case(b"__halt_compiler") { K::Name(word) }
            else if linking && [b"trait".as_slice(),b"clone",b"goto",b"enum",b"insteadof",b"yield",b"from",b"global",b"declare",b"exit",b"die"].iter().any(|n|word.eq_ignore_ascii_case(n)){ K::Name(word) }
            else if !inspect && [b"class".as_slice(),b"trait",b"interface",b"enum",b"new",b"yield",b"from",b"fn",b"global",b"public",b"private",b"protected",b"abstract",b"final",b"readonly",b"declare",b"goto",b"include",b"include_once",b"require",b"require_once",b"eval",b"exit",b"die",b"isset",b"empty",b"clone",b"implements",b"insteadof",b"enddeclare",b"__halt_compiler"].iter().any(|w|word.eq_ignore_ascii_case(w)) { return Err(err(pos,"unsupported keyword")); }
            else { K::Name(word) }
        } else {
            // Dispatch by prefix once. Longer operators precede their shorter forms.
            let (op, width) = match tail {
                [b'=', b'=', b'=', ..] => (K::Eq, 3),
                [b'!', b'=', b'=', ..] => (K::Ne, 3),
                [b'?', b'?', b'=', ..] => (K::CoalesceAssign, 3),
                [b'?', b'?', ..] => (K::Coalesce, 2),
                [b'&', b'&', ..] => (K::And, 2),
                [b'|', b'|', ..] => (K::Or, 2),
                [b'<', b'<', b'=', ..] => (K::Update(Op::ShiftLeft), 3),
                [b'>', b'>', b'=', ..] => (K::Update(Op::ShiftRight), 3),
                [b'<', b'<', ..] => (K::ShiftLeft, 2),
                [b'>', b'>', ..] => (K::ShiftRight, 2),
                [b'&', b'=', ..] => (K::Update(Op::BitAnd), 2),
                [b'|', b'=', ..] => (K::Update(Op::BitOr), 2),
                [b'^', b'=', ..] => (K::Update(Op::BitXor), 2),
                [b'<', b'=', b'>', ..] => (K::Spaceship, 3),
                [b'=', b'=', ..] => (K::LooseEq, 2),
                [b'!', b'=', ..] | [b'<', b'>', ..] => (K::LooseNe, 2),
                [b'<', b'=', ..] => (K::LessEq, 2),
                [b'>', b'=', ..] => (K::GreaterEq, 2),
                [b':', b':', ..] => (K::Scope, 2),
                [b'?', b'-', b'>', ..] => (K::NullsafeMember, 3),
                [b'-', b'>', ..] => (K::Member, 2),
                [b'=', b'>', ..] => (K::Arrow, 2),
                [b'.', b'.', b'.', ..] => (K::Ellipsis, 3),
                [b'+', b'+', ..] => (K::Inc, 2),
                [b'-', b'-', ..] => (K::Dec, 2),
                [b'+', b'=', ..] => (K::Update(Op::Add), 2),
                [b'-', b'=', ..] => (K::Update(Op::Sub), 2),
                [b'*', b'*', b'=', ..] => (K::Update(Op::Pow), 3),
                [b'*', b'*', ..] => (K::Pow, 2),
                [b'*', b'=', ..] => (K::Update(Op::Mul), 2),
                [b'/', b'=', ..] => (K::Update(Op::Div), 2),
                [b'%', b'=', ..] => (K::Update(Op::Mod), 2),
                [b'.', b'=', ..] => (K::Update(Op::Concat), 2),
                [b'@', ..] if linking => (K::Silence, 1),
                [b'(', ..] => (K::Lp, 1),
                [b')', ..] => (K::Rp, 1),
                [b'{', ..] => (K::Lb, 1),
                [b'}', ..] => (K::Rb, 1),
                [b'[', ..] => (K::Ls, 1),
                [b']', ..] => (K::Rs, 1),
                [b';', ..] => (K::Semi, 1),
                [b',', ..] => (K::Comma, 1),
                [b'?', ..] => (K::Question, 1),
                [b':', ..] => (K::Colon, 1),
                [b'=', ..] => (K::Assign, 1),
                [b'+', ..] => (K::Add, 1),
                [b'-', ..] => (K::Sub, 1),
                [b'*', ..] => (K::Mul, 1),
                [b'/', ..] => (K::Div, 1),
                [b'%', ..] => (K::Mod, 1),
                [b'.', ..] => (K::Dot, 1),
                [b'<', ..] => (K::Less, 1),
                [b'>', ..] => (K::Greater, 1),
                [b'!', ..] => (K::Not, 1),
                [b'&', ..] => (K::Amp, 1),
                [b'|', ..] => (K::BitOr, 1),
                [b'^', ..] => (K::BitXor, 1),
                [b'~', ..] => (K::BitNot, 1),
                [b'\\', ..] => (K::NamespaceSeparator, 1),
                _ => return Err(err(pos, "unsupported token")),
            };
            i += width;
            op
        };
        push_token(&mut ts, k, pos)?;
        // Payload bytes need not be PHP or UTF-8. Recognise only the full
        // outer statement, never the same text inside strings or comments.
        if linking && matches!(k,K::Semi) && ts.len()>=4 {
            let start=ts.len()-4;
            if matches!(ts[start].k,K::Name(n) if n.eq_ignore_ascii_case(b"__halt_compiler"))
                && ts[start+1].k==K::Lp && ts[start+2].k==K::Rp
                && (start==0 || matches!(ts[start-1].k,K::Semi|K::Rb|K::InlineText(_))) {
                let mut depth=0usize;
                for token in &ts[..start] {
                    match token.k {
                        K::Lb=>depth+=1,
                        K::Rb=>depth=depth.checked_sub(1).ok_or_else(||err(pos,"unbalanced block"))?,
                        _=>{}
                    }
                }
                if depth!=0{return Err(err(pos,"halt outside outer scope"));}
                push_token(&mut ts,K::Eof,i)?;
                return Ok((ts,docs));
            }
        }
    }
    push_token(&mut ts, K::Eof, s.len())?;
    Ok((ts, docs))
}
struct LoopContext { protected_depth: usize, finally_depth: usize, head: usize, breaks: Vec<usize>, cleanup: Option<(usize,usize)>, is_switch: bool, switch_temp: Option<usize> }
struct Symbol<'a> { declaration_line:u32, closure_variadic: bool, closure_identity: Option<ClosureIdentity>, parameter_defaults: Vec<Value>, return_type: Option<ReturnType>, name: &'a [u8], source_name: &'a [u8], sites: Vec<Site>, class: Option<usize>, function: Option<Function>, variables: Vec<(&'a [u8],usize)> }
fn string_comparison_options(name: &[u8]) -> Option<(bool, bool)> {
    const COMPARISONS: [(&[u8], bool, bool); 4] = [
        (b"strcmp", false, false),
        (b"strncmp", true, false),
        (b"strcasecmp", false, true),
        (b"strncasecmp", true, true),
    ];
    COMPARISONS.iter().find_map(|&(function, bounded, ignore_case)| {
        name.eq_ignore_ascii_case(function).then_some((bounded, ignore_case))
    })
}

#[derive(Clone, Copy)]
enum SourceConstant { Line, File, Directory }

impl SourceConstant {
    fn named(name: &[u8]) -> Option<Self> {
        if name.eq_ignore_ascii_case(b"__LINE__") { Some(Self::Line) }
        else if name.eq_ignore_ascii_case(b"__FILE__") { Some(Self::File) }
        else if name.eq_ignore_ascii_case(b"__DIR__") { Some(Self::Directory) }
        else { None }
    }
}

fn integer_constant(name: &[u8]) -> Option<i64> {
    match name {
        b"SEEK_SET"=>Some(0),b"SEEK_CUR"=>Some(1),b"SEEK_END"=>Some(2),
        b"PHP_INT_MIN" => Some(i64::MIN),
        b"PHP_INT_MAX" => Some(i64::MAX),
        b"PHP_INT_SIZE" => Some(i64::BITS as i64 / 8),
        b"INI_USER" => Some(1),
        b"INI_PERDIR" => Some(2),
        b"INI_SYSTEM" => Some(4),
        b"INI_ALL" => Some(7),
        _ => execution::global_constants::version_number(name).or_else(||crate::ini::Settings::error_constant(name).map(i64::from)),
    }
}

// Discover reference parameter positions before compiling bodies (forward calls and recursion).
// The full parser still checks declaration grammar, scope, arity and duplicates.
// The optional default is a token index into the original bounded source.
struct Signature<'a> { name: &'a [u8], mask: u32, defaults: [Option<usize>; MAX_ARGS], names: [Option<&'a [u8]>; MAX_ARGS], count: usize, variadic: bool }
fn signatures<'a>(ts: &[Token<'a>], classes: &[classes::ClassPlan<'a>]) -> Result<Vec<Signature<'a>>, CompileError> {
    let mut result = Vec::new();
    let token = |i: usize| ts.get(i).map(|t| t.k).unwrap_or(K::Eof);
    let mut methods = classes.iter().flat_map(|class| class.methods.iter()).map(|method| method.declaration).peekable();
    for (i,t) in ts.iter().enumerate() {
        if t.k != K::Function { continue; }
        if methods.peek() == Some(&i) { methods.next(); continue; }
        // Anonymous declarations are expressions, linked later as Closure bodies.
        if token(i + 1) == K::Lp { continue; }
        let K::Name(name) = token(i+1) else { return Err(err(t.pos,"expected function name")); };
        if name.eq_ignore_ascii_case(b"var_dump") { return Err(err(t.pos, "cannot redeclare var_dump")); }
        if name.eq_ignore_ascii_case(b"print_r") { return Err(err(t.pos, "cannot redeclare print_r")); }
        if name.eq_ignore_ascii_case(b"bin2hex") { return Err(err(t.pos, "cannot redeclare bin2hex")); }
        if name.eq_ignore_ascii_case(b"get_class") { return Err(err(t.pos, "cannot redeclare get_class")); }
        if execution::TypeOperation::named(name).is_some() { return Err(err(t.pos, "cannot redeclare type inspection function")); }
        if string_comparison_options(name).is_some() {
            return Err(err(t.pos, "cannot redeclare string comparison function"));
        }
        if name.eq_ignore_ascii_case(b"strlen") { return Err(err(t.pos, "cannot redeclare strlen")); }
        if name.eq_ignore_ascii_case(b"intdiv") { return Err(err(t.pos, "cannot redeclare intdiv")); }
        if name.eq_ignore_ascii_case(b"range") { return Err(err(t.pos, "cannot redeclare range")); }
        if name.eq_ignore_ascii_case(b"str_repeat") { return Err(err(t.pos, "cannot redeclare str_repeat")); }
        if global_constants::builtin(name) { return Err(err(t.pos, "cannot redeclare global constant function")); }
        if token(i+2) != K::Lp { return Err(err(t.pos,"expected parameter list")); }
        let mut j=i+3; let mut n=0; let mut mask=0u32; let mut defaults=[None; MAX_ARGS]; let mut names=[None;MAX_ARGS]; let mut optional=false; let mut variadic=false;
        while token(j) != K::Rp {
            if n>=MAX_ARGS { return Err(err(t.pos,"too many parameters")); }
            if let Some(next) = parameters::scan_prefix(ts, j) { j = next; }
            let by_ref=token(j)==K::Amp; if by_ref { mask |= 1u32 << n; j+=1; }
            let rest=token(j)==K::Ellipsis; if rest {if by_ref{return Err(err(t.pos,"variadic reference unsupported"));}j+=1;}
            let K::Var(param)=token(j) else { return Err(err(t.pos,"expected parameter")); };
            if names[..n].contains(&Some(param)) { return Err(err(t.pos,"duplicate parameter")); }
            names[n]=Some(param);
            j+=1;
            if rest {
                variadic=true;n+=1;
                if token(j)==K::Comma {j+=1;}
                if token(j)!=K::Rp{return Err(err(t.pos,"variadic parameter must be last"));}
                break;
            }
            if token(j)==K::Assign {
                if by_ref {return Err(err(t.pos,"default reference parameter unsupported"));}
                j+=1; defaults[n]=Some(j); optional=true;
                j = parameters::default_end(ts, j).ok_or_else(|| err(t.pos, "default must be a supported scalar constant expression"))?;
            } else if optional {return Err(err(t.pos,"required parameter after optional unsupported"));}
            n+=1;
            if token(j)==K::Rp {break;}
            if token(j)!=K::Comma {return Err(err(t.pos,"unsupported parameter list"));}
            j+=1;
        }
        crate::memory::reserve(&mut result,1,MAX_FUNCTIONS).map_err(|_|err(t.pos,"function signature capacity"))?;
        result.push(Signature{name,mask,defaults,names,count:n,variadic});
    }
    Ok(result)
}
// Arrow functions capture referenced outer variables by value, implicitly.
// The capture list is populated during expression code generation, and shares
// the same closure instruction/heap ownership contracts as function() use().
struct ArrowCapture<'a> {
    // Live slots in the immediately enclosing frame at creation time.
    outer_variables: Vec<(&'a [u8], usize)>,
    // Lexical names visible in more distant ancestors. A nested arrow must
    // hoist these through every intermediate frame before emitting IR.
    remote_variables: Vec<&'a [u8]>,
    captures: Vec<(usize, usize, bool)>,
    // (source spelling, capture position) awaiting an intermediate slot.
    // No placeholder may survive into an emitted CreateClosure instruction.
    unresolved: Vec<(&'a [u8], usize)>,
}
struct Parser<'a> { class_defaults: bool, attributes:link::attributes::Attributes, request:Option<usize>,destructors:bool, handlers:Option<usize>, static_roots:Vec<(usize,usize,usize)>, global_returns:link::globals::Plans<'a>,global_names:Vec<&'a [u8]>, labels:link::Labels<'a>, linking:bool, named_callable: Option<(Option<usize>, &'a [u8])>, closure_lines: Vec<u32>, closure_type_scope: Option<usize>, default_work: usize, destructure_work: usize, declaration: Option<DeclarationDiagnostic>, source: &'a [u8], source_path: Option<&'a Path>, return_type: Option<ReturnType>, php_diagnostics: bool, sites: Vec<Site>, line_breaks: Vec<usize>, protected_depth: usize, finally_depth: usize, signatures: Vec<Signature<'a>>, ts: Vec<Token<'a>>, at: usize, arrow_capture: Option<ArrowCapture<'a>>, vars: Vec<(&'a [u8],usize)>, code: Vec<I>, slots: usize, limits: Limits, loops: Vec<LoopContext>, symbols: Vec<Symbol<'a>>, emitted: usize, has_word_logic: bool, nested_paths: bool, closed_foreach: bool, class_plans:Vec<classes::ClassPlan<'a>>, classes:Vec<execution::Class>, in_method:bool, method_body:bool, closure_this:bool,optional_receiver:bool, class_metadata_left:usize, type_infos:Vec<execution::class_authority::TypeInfo>, lexical_class:Option<usize>, typed_properties:bool }
impl<'a> Parser<'a> {
    fn cur(&self) -> Token<'a> { self.ts[self.at] }
    fn error(&self, m: &'static str) -> CompileError { err(self.cur().pos,m) }
    #[cold]
    #[inline(never)]
    fn declaration_error(&mut self, pos: usize, parse: bool, pieces: &[&[u8]]) -> CompileError {
        if self.php_diagnostics {
            let Ok(message) = ByteString::from_slices(pieces, 8192, 8192) else {
                return err(pos, "declaration diagnostic capacity");
            };
            self.declaration = Some(DeclarationDiagnostic { active_file:true, parse, message });
        }
        err(pos, "invalid return type declaration")
    }

    fn take(&mut self) -> Token<'a> { let t=self.cur(); if t.k != K::Eof { self.at+=1; } t }
    fn eat(&mut self,k:K<'a>) -> bool { if self.cur().k==k { self.take(); true } else { false } }
    fn expect(&mut self,k:K<'a>) -> Result<(),CompileError> { if self.eat(k) { Ok(()) } else { Err(self.error("unexpected token")) } }
    fn depth(&self,d:usize) -> Result<(),CompileError> { if d>DEPTH { Err(self.error("nesting limit")) } else { Ok(()) } }
    fn slot(&mut self) -> Result<usize,CompileError> {
        if self.slots>=self.limits.slots { return Err(self.error("slot limit")); }
        let s=self.slots; self.slots+=1; Ok(s)
    }
    fn immutable_this(&self, slot: usize) -> bool {
        self.vars.iter().any(|(name, index)| *name == b"this" && *index == slot)
    }
    fn variable(&mut self,n:&'a [u8]) -> Result<usize,CompileError> {
        if n==b"this" && !self.in_method && (!self.closure_this || self.optional_receiver) {
            if !self.php_diagnostics || !self.linking{return Err(self.error("special variable unsupported"));}
            if matches!(self.cur().k,K::Assign|K::Update(_)|K::Inc|K::Dec|K::CoalesceAssign){return Err(self.error("cannot modify this"))}
            let quiet=self.at>=3 && self.ts[self.at-2].k==K::Lp && matches!(self.ts[self.at-3].k,K::Isset|K::Empty);
            let receiver=self.vars.iter().find(|(name,_)|*name==n).map(|v|v.1).filter(|_|self.optional_receiver);
            if !quiet && self.cur().k!=K::Coalesce{
                let skip=if let Some(src)=receiver{
                    let dst=self.slot()?;
                    self.emit(I::Presence{src,dst,empty:true})?;
                    Some(self.emit(I::JumpIfFalse{src:dst,target:0})?)
                }else{None};
                let message=ByteString::from_bytes(b"Using $this when not in object context",self.limits.string_bytes).map_err(|_|self.error("message capacity"))?;
                self.emit_at(I::StaticConstructorFault{message:Some(message)},self.ts[self.at.saturating_sub(1)].pos,0)?;
                if let Some(branch)=skip{self.patch(branch)?;}
                if let Some(src)=receiver{return Ok(src)}
                return self.slot();
            }
            if let Some(src)=receiver{return Ok(src)}
            return self.constant(Value::Null);
        }
        if let Some((_,s))=self.vars.iter().find(|(name,_)| *name==n) { return Ok(*s); }
        // Only an arrow expression has implicit lexical capture. Ordinary
        // functions and explicit-use Closures continue to own their own CVs.
        let origin = self.arrow_capture.as_ref().and_then(|scope| {
            scope.outer_variables.iter().find(|(name,_)| *name==n).map(|(_,slot)|*slot)
        });
        let remote = self.arrow_capture.as_ref().is_some_and(|scope|
            scope.remote_variables.contains(&n));
        if let Some(scope) = &self.arrow_capture {
            // Unknown lexical names need PHP's undefined-variable warning
            // semantics, so never manufacture a silent null capture.
            if origin.is_none() && !remote {
                return Err(self.error("arrow lexical variable not in enclosing scope"));
            }
            if scope.captures.len() >= MAX_ARGS {
                return Err(self.error("arrow function capture capacity"));
            }
        }
        let s = self.slot()?;
        crate::memory::reserve(&mut self.vars, 1, self.limits.slots)
            .map_err(|_| self.error("variable capacity"))?;
        self.vars.push((n, s));
        if self.arrow_capture.is_some() {
            let pos = self.cur().pos;
            let scope = self.arrow_capture.as_mut().ok_or_else(|| err(pos, "lost arrow capture scope"))?;
            let index = scope.captures.len();
            crate::memory::reserve(&mut scope.captures, 1, MAX_ARGS)
                .map_err(|_| err(pos, "arrow function capture capacity"))?;
            scope.captures.push((origin.unwrap_or(usize::MAX), s, false));
            if origin.is_none() {
                crate::memory::reserve(&mut scope.unresolved, 1, MAX_ARGS)
                    .map_err(|_| err(pos, "arrow transitive capture capacity"))?;
                scope.unresolved.push((n, index));
            }
        }
        Ok(s)
    }

    /// Introduce a free variable into an intermediate arrow frame. The
    /// innermost Closure holds a *copy* of this slot; the intermediate arrow
    /// itself must capture the value from its lexical creator. At each nesting
    /// level, an unresolved source is patched before its IR is emitted.
    fn hoist_into_arrow_parent(
        &self,
        name: &'a [u8],
        pos: usize,
        variables: &mut Vec<(&'a [u8], usize)>,
        slots: &mut usize,
        parent: &mut Option<ArrowCapture<'a>>,
    ) -> Result<usize, CompileError> {
        if let Some((_, slot)) = variables.iter().find(|(known, _)| *known == name) {
            return Ok(*slot);
        }
        let scope = parent.as_mut().ok_or_else(|| err(pos, "missing arrow lexical scope"))?;
        let origin = scope.outer_variables.iter()
            .find(|(known, _)| *known == name).map(|(_, slot)| *slot);
        if origin.is_none() && !scope.remote_variables.contains(&name) {
            return Err(err(pos, "arrow lexical variable not in ancestor scope"));
        }
        if *slots >= self.limits.slots || scope.captures.len() >= MAX_ARGS {
            return Err(err(pos, "arrow transitive capture capacity"));
        }
        crate::memory::reserve(variables, 1, self.limits.slots)
            .map_err(|_| err(pos, "arrow lexical slot capacity"))?;
        crate::memory::reserve(&mut scope.captures, 1, MAX_ARGS)
            .map_err(|_| err(pos, "arrow capture capacity"))?;
        if origin.is_none() {
            crate::memory::reserve(&mut scope.unresolved, 1, MAX_ARGS)
                .map_err(|_| err(pos, "arrow unresolved capture capacity"))?;
        }
        let slot = *slots;
        *slots += 1;
        variables.push((name, slot));
        let index = scope.captures.len();
        scope.captures.push((origin.unwrap_or(usize::MAX), slot, false));
        if origin.is_none() { scope.unresolved.push((name, index)); }
        Ok(slot)
    }

    fn line(&self, offset: usize) -> u32 {
        1 + self.line_breaks.partition_point(|&start| start <= offset) as u32
    }

    fn emit_at(&mut self, i: I, offset: usize, supplied: usize) -> Result<usize, CompileError> {
        let pc = self.push_instruction(i)?;
        crate::memory::reserve(&mut self.sites, 1, self.limits.instructions)
            .map_err(|_| err(offset, "source location capacity"))?;
        self.sites.push(Site { pc, line: self.line(offset), supplied, direct:false,called_class:None });
        Ok(pc)
    }

    fn emit(&mut self, i: I) -> Result<usize, CompileError> {
        if self.php_diagnostics || matches!(i, I::Throw { .. }) || matches!(i, I::Binary { op, .. } if op.arithmetic_symbol().is_some()) {
            let previous = self.at.saturating_sub(1);
            return self.emit_at(i, self.ts[previous].pos, 0);
        }
        self.push_instruction(i)
    }

    fn push_instruction(&mut self,i:I) -> Result<usize,CompileError> {
        if self.emitted >= self.limits.instructions { return Err(self.error("total instruction limit")); }
        crate::memory::reserve(&mut self.code,1,self.limits.instructions).map_err(|_| self.error("instruction capacity"))?;
        let at=self.code.len(); self.code.push(i); self.emitted+=1; Ok(at)
    }
    fn patch(&mut self,at:usize) -> Result<(),CompileError> {
        let end=self.code.len(); let pos=self.cur().pos;
        match self.code.get_mut(at) { Some(I::Jump{target}|I::Leave{target,..}|I::JumpIfFalse{target,..}|I::ForeachNext{end:target,..}|I::ForeachRefNext{end:target,..}|I::ForeachValueNext{end:target,..})=>{*target=end;Ok(())}, _=>Err(err(pos,"invalid compiler jump")) }
    }
    fn constant(&mut self,v:Value) -> Result<usize,CompileError> { let dst=self.slot()?; self.emit(I::Const{dst,value:v})?; Ok(dst) }
    fn number(&self,raw:&[u8],negative:bool,pos:usize) -> Result<Value,CompileError> {
        let mut cleaned=Vec::new();
        let raw=if raw.contains(&b'_'){
            cleaned.try_reserve_exact(raw.len()).map_err(|_|err(pos,"numeric reservation"))?;
            cleaned.extend(raw.iter().copied().filter(|&b|b!=b'_'));cleaned.as_slice()
        }else{raw};
        let text=std::str::from_utf8(raw).map_err(|_|err(pos,"invalid number"))?;
        if let Some(radix)=explicit_radix(raw){
            let x=i64::from_str_radix(&text[2..],radix).map_err(|_|err(pos,"integer literal out of scope"))?;
            return Ok(Value::Int(if negative{-x}else{x}));
        }
        if raw.iter().any(|&b|matches!(b,b'.'|b'e'|b'E')) {
            let x=text.parse::<f64>().map_err(|_|err(pos,"invalid float"))?;
            if !x.is_finite(){return Err(err(pos,"float literal out of scope"));}
            Ok(Value::Float(if negative{-x}else{x}))
        }else{
            let radix=if raw.len()>1 && raw[0]==b'0'{8}else{10};
            let x=i64::from_str_radix(text,radix).map_err(|_|err(pos,"integer literal out of scope"))?;
            Ok(Value::Int(if negative{-x}else{x}))
        }
    }
    fn source_constant(&self, kind: SourceConstant, pos: usize) -> Result<Value, CompileError> {
        if let SourceConstant::Line = kind {
            return Ok(Value::Int(i64::from(self.line(pos))));
        }
        let file = self.source_path.ok_or_else(|| err(pos, "source path required for magic constant"))?;
        let path = match kind {
            SourceConstant::File => file,
            SourceConstant::Directory => file.parent().ok_or_else(|| err(pos, "source path has no directory"))?,
            SourceConstant::Line => unreachable!("line is handled above"),
        };
        ByteString::from_bytes(path.as_os_str().as_encoded_bytes(), self.limits.string_bytes)
            .map(Value::Bytes)
            .map_err(|_| err(pos, "source path constant capacity"))
    }
    fn default_value(&mut self)->Result<Value,CompileError>{
        let (value, end, work) = constant_expression::evaluate(self)?;
        self.at = end;
        self.default_work = work;
        Ok(value)
    }
    // Store only folded, immutable scalar values. The linked callable owns
    // this metadata; every invocation receives its own register value.
    fn retain_parameter_default(&mut self, defaults: &mut Vec<Value>, value: Value) -> Result<(), CompileError> {
        if !matches!(&value, Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::Bytes(_)) {
            return Err(self.error("callable default must be scalar"));
        }
        // The constant evaluator already charged the payload bytes against
        // the shared compilation work budget. Charge the retained Value too,
        // without shrinking the existing per-string or class metadata limits.
        self.default_work = self.default_work.checked_sub(std::mem::size_of::<Value>())
            .ok_or_else(|| self.error("constant expression work limit"))?;
        crate::memory::reserve(defaults, 1, MAX_ARGS)
            .map_err(|_| self.error("callable default capacity"))?;
        defaults.push(value);
        Ok(())
    }
    fn default_atom(&self,t:Token<'a>,negative:bool)->Result<Value,CompileError>{
        match t.k {
            K::Num(raw)=>self.number(raw,negative,t.pos),
            K::True=>Ok(Value::Bool(true)),K::False=>Ok(Value::Bool(false)),K::Null=>Ok(Value::Null),
            K::Str(raw,double)=>Ok(Value::Bytes(string_literal::decode(raw,double,self.limits.string_bytes,t.pos)?)),
            K::NameLiteral(name) => ByteString::from_bytes(name, self.limits.string_bytes).map(Value::Bytes).map_err(|_| err(t.pos, "name literal capacity")),
            K::Name(name) => {
                if name == b"PHP_EOL" {
                    let bytes: &[u8] = if cfg!(windows) { b"\r\n" } else { b"\n" };
                    ByteString::from_bytes(bytes, self.limits.string_bytes).map(Value::Bytes).map_err(|_| err(t.pos, "PHP_EOL capacity"))
                } else if let Some(kind) = SourceConstant::named(name) {
                    self.source_constant(kind, t.pos)
                } else {
                    integer_constant(name).map(Value::Int)
                        .ok_or_else(|| err(t.pos, "default must be a scalar literal"))
                }
            },
            _=>Err(err(t.pos,"default must be a scalar literal")),
        }
    }
    fn declared_default(&mut self, token: usize) -> Result<Value, CompileError> {
        let saved = self.at;
        self.at = token;
        let value = self.default_value();
        self.at = saved;
        value
    }
    fn platform_eol(&mut self, pos: usize) -> Result<usize, CompileError> {
        let bytes: &[u8] = if cfg!(windows) { b"\r\n" } else { b"\n" };
        let value = ByteString::from_bytes(bytes, self.limits.string_bytes)
            .map_err(|_| err(pos, "PHP_EOL capacity"))?;
        self.constant(Value::Bytes(value))
    }

    fn prefix(&mut self,d:usize) -> Result<usize,CompileError> {
        self.depth(d)?; let t=self.take();
        let v=match t.k {
            K::Cast(kind)=>{let src=self.expr(70,d+1)?;let dst=self.slot()?;self.emit(I::Cast{dst,kind,src})?;return Ok(dst);},
            K::BoolCast=>{let src=self.expr(70,d+1)?;let dst=self.slot()?;self.emit(I::Truth{dst,src,negate:false})?;return Ok(dst);},
            K::Silence=>{
                self.emit_at(I::Silence{begin:true},t.pos,0)?;
                let src=self.expr(70,d+1)?;
                // A plain variable otherwise stays unread until its consumer.
                let dst=self.slot()?;
                self.emit_at(I::Copy{dst,src},t.pos,0)?;
                self.emit_at(I::Silence{begin:false},t.pos,0)?;
                return Ok(dst)
            },
            K::Not=>{let src=self.expr(60,d+1)?;let dst=self.slot()?;self.emit(I::Truth{dst,src,negate:true})?;return Ok(dst);},
            K::Var(n)=>{
                let target=self.variable(n)?;
                if self.cur().k == K::Lp {
                    let target=self.handler_read(target,t.pos)?;
                    return self.dynamic_function_call(target,d+1,t.pos);
                }
                if matches!(self.cur().k,K::Inc|K::Dec){
                    let op=self.take().k;
                    if self.cur().k==K::NullsafeMember {return Err(self.error("nullsafe operator in write context"));}
                    return self.update_expression(target,op,false);
                }
                if self.path_update_ahead(){return self.compound_update(target,None,d);}
                return self.handler_read(target,t.pos);
            },
            K::Inc|K::Dec=>{
                let target=self.named_slot()?;
                if self.cur().k==K::NullsafeMember {return Err(self.error("nullsafe operator in write context"));}
                if matches!(self.cur().k,K::Ls|K::Member){return self.compound_update(target,Some(t.k),d);}
                return self.update_expression(target,t.k,true);
            },
            K::FoldedName(name) => {
                let lower=ByteString::from_byte_fn(name.len(),self.limits.string_bytes,|i|name[i].to_ascii_lowercase()).map_err(|_|self.error("alias capacity"))?;
                return self.constant(Value::Bytes(lower));
            },
            K::NameLiteral(name) => {
                let value = ByteString::from_bytes(name, self.limits.string_bytes).map_err(|_| err(t.pos, "name literal capacity"))?;
                return self.constant(Value::Bytes(value));
            },
            K::ConstantName(name, fallback) => return self.read_global_constant(name, fallback, t.pos),
            K::Name(name) => {
                if self.linking && name.eq_ignore_ascii_case(b"clone") {
                    if self.destructors {return Err(err(t.pos,"clone with destructor tracking"));}
                    let start=self.code.len();
                    let first=self.slots;
                    let src=self.expr(90,d+1)?;
                    // A receiver allocated only to evaluate this operand can
                    // die before the copy. Never drop named variables or a
                    // receiver borrowed from the surrounding expression.
                    let end=self.code.len();
                    for pc in start..end {
                        if let I::ClassNew{dst:temp,..}|I::ObjectNew{dst:temp}=self.code[pc] {
                            if temp!=src && temp>=first && !self.vars.iter().any(|(_,s)|*s==temp){
                                self.emit(I::Clear{slot:temp})?;
                            }
                        }
                    }
                    let temporary=src>=first && !self.vars.iter().any(|(_,s)|*s==src)
                        && self.code[start..end].iter().any(|i|matches!(i,
                            I::ClassNew{dst,..}|I::ObjectNew{dst}|I::MethodCall{dst,..}|
                            I::MethodNamedCall{dst,..}|I::PropertyGet{dst,..} if *dst==src));
                    let dst=self.slot()?;
                    self.emit_at(I::CloneObject{dst,src,temporary},t.pos,0)?;
                    if self.class_plans.iter().any(|p|p.methods.iter().any(|m|m.name.eq_ignore_ascii_case(b"__clone"))){
                        let mut args=Vec::new();
                        crate::memory::reserve(&mut args,1,1).map_err(|_|self.error("clone receiver capacity"))?;
                        args.push(dst);
                        let ignored=self.slot()?;
                        self.emit_at(I::CloneCall{dst:ignored,args},t.pos,0)?;
                    }
                    return Ok(dst);
                }
                if self.eat(K::Scope) { return self.static_call(name, d + 1, t.pos); }
                if self.cur().k != K::Lp {
                    if name == b"PHP_EOL" { return self.platform_eol(t.pos); }
                    if let Some(kind) = SourceConstant::named(name) {
                        let value = self.source_constant(kind, t.pos)?;
                        return self.constant(value);
                    }
                    if let Some(value) = integer_constant(name) {
                        return self.constant(Value::Int(value));
                    }
                    return self.read_global_constant(name, None, t.pos);
                }
                return self.call(name, d + 1, t.pos);
            },
            K::NamespaceSeparator => {
                let member = self.take();
                if let K::Name(name) = member.k {
                    if self.cur().k != K::Lp && self.cur().k != K::Scope {
                        if name == b"PHP_EOL" { return self.platform_eol(t.pos); }
                        if let Some(value) = integer_constant(name) {
                            return self.constant(Value::Int(value));
                        }
                    }
                }
                return Err(err(t.pos, "expected supported expression"));
            },
            K::Function=>return self.anonymous_function(d+1,t.pos,false),
            K::Fn=>return self.arrow_function(d+1,t.pos,false),
            K::Static if self.linking && self.cur().k==K::Scope && self.ts.get(self.at+1).is_some_and(|t|t.k==K::Class)=>{
                self.take();self.take();
                let dst=self.slot()?;
                self.emit_at(I::CalledClass{dst},t.pos,0)?;
                return Ok(dst)
            },
            K::Static if self.linking && self.in_method && self.eat(K::Scope)=>return self.static_call(b"static",d+1,t.pos),
            K::Static=>{
                // At global scope a static Closure has no `$this` binding,
                // the same explicit restriction already enforced on ordinary
                // Closures by this compiler. Static class scopes remain closed.
                let kind=self.take();
                match kind.k {
                    K::Function=>return self.anonymous_function(d+1,t.pos,true),
                    K::Fn=>return self.arrow_function(d+1,t.pos,true),
                    _=>return Err(err(t.pos,"static expression not supported")),
                }
            },
            K::Match=>return self.match_expression(d+1,t.pos),
            K::Isset=>return self.isset_expression(d+1),
            K::Empty=>{self.expect(K::Lp)?;let start=self.code.len();let mut chain=Chain::default();let src=self.expr_pending(0,d+1,&mut chain)?;self.expect(K::Rp)?;self.quietify(start,src,&chain,QuietMode::Empty);self.finish_nullsafe(src,&mut chain)?;let dst=self.slot()?;self.emit(I::Presence{dst,src,empty:true})?;return Ok(dst);},
            K::New=>return self.new_object(d),
            K::Throw => {
                // Throw binds below assignment and word logic. Its operand
                // runs first and this instruction has no normal successor.
                let src = self.expr(0, d + 1)?;
                self.emit(I::Throw { src })?;
                return self.slot();
            },
            K::Print => {
                // Assignment binds above print. The word operators and/xor/or bind below it.
                let src = self.expr(prec::ASSIGN, d + 1)?;
                self.emit(I::Emit { src })?;
                return self.constant(Value::Int(1));
            },
            K::Ls | K::Array => {
                let end = if t.k == K::Array {
                    self.expect(K::Lp)?;
                    K::Rp
                } else {
                    K::Rs
                };
                let dst = self.slot()?;
                self.emit(I::ArrayNew { dst })?;
                if !self.eat(end) {
                    loop {
                        if self.eat(K::Ellipsis) {
                            let site=self.cur().pos;
                            if matches!(self.cur().k,K::Num(raw) if raw.iter().all(u8::is_ascii_digit) && raw.len()<19)
                                && self.ts.get(self.at+1).is_some_and(|t|t.k==end||t.k==K::Comma) {
                                return Err(self.declaration_error(site,false,&[b"Only arrays and Traversables can be unpacked, int given"]));
                            }
                            let input=self.expr(0,d+1)?;
                            self.collect_array(dst,input,link::Collect::Merge,site)?;
                            if self.eat(end){break}
                            self.expect(K::Comma)?;
                            if self.eat(end){break}
                            continue
                        }
                        let first = self.expr(0, d + 1)?;
                        let (key, src) = if self.eat(K::Arrow) {
                            (Some(first), self.expr(0, d + 1)?)
                        } else {
                            (None, first)
                        };
                        self.emit(I::ArraySet { array: dst, key, src })?;
                        if self.eat(end) { break; }
                        self.expect(K::Comma)?;
                        if self.eat(end) { break; }
                    }
                }
                return Ok(dst);
            },
            K::Count=>{self.expect(K::Lp)?;let array=self.expr(0,d+1)?;self.expect(K::Rp)?;let dst=self.slot()?;self.emit(I::ArrayCount{dst,array})?;return Ok(dst);},

            K::Num(n)=>self.number(n,false,t.pos)?,
            K::Sub|K::Add|K::BitNot=>{
                // Retain the established literal lowering, including signed zero.
                if t.k!=K::BitNot {
                    if let K::Num(raw)=self.cur().k {
                        if !self.ts.get(self.at+1).is_some_and(|n|matches!(n.k,K::Ls|K::Member|K::NullsafeMember|K::Pow)) {
                            let n=self.take();return self.constant(self.number(raw,t.k==K::Sub,n.pos)?);
                        }
                    }
                }
                let op=match t.k {K::Sub=>UnaryOp::Minus,K::Add=>UnaryOp::Plus,_=>UnaryOp::BitNot};
                let src=self.expr(70,d+1)?;let dst=self.slot()?;
                self.emit(I::Unary{dst,op,src})?;return Ok(dst);
            },
            K::True=>Value::Bool(true),K::False=>Value::Bool(false),K::Null=>Value::Null,
            K::Interpolated(raw, origin, kind) => return self.interpolated_string(raw, origin, kind),
            K::Str(raw,double)=>Value::Bytes(string_literal::decode(raw,double,self.limits.string_bytes,t.pos)?), _=>return Err(err(t.pos,"expected supported expression")),
        }; self.constant(v)
    }
    fn interpolated_string(&mut self, raw: &'a [u8], origin: usize, kind: LiteralKind) -> Result<usize, CompileError> {
        let mut cursor = 0;
        let mut parts = Vec::new();
        while cursor < raw.len() {
            let offset = origin + cursor;
            let (literal, interpolation) = string_literal::next_fragment(raw, &mut cursor, origin)?;
            crate::memory::reserve(&mut parts, usize::from(!literal.is_empty()) + usize::from(interpolation.is_some()), execution::MAX_INTERPOLATION_PARTS)
                .map_err(|_| err(offset, "interpolation part limit"))?;
            if !literal.is_empty() {
                let value = string_literal::decode(literal, kind, self.limits.string_bytes, offset)?;
                parts.push(self.constant(Value::Bytes(value))?);
            }
            if let Some(interpolation) = interpolation {
                let array = self.variable(interpolation.name)?;
                let array=self.handler_read(array,offset)?;
                let part = if let string_literal::Access::Property(property) = interpolation.access {
                    let name = ByteString::from_bytes(property, self.limits.string_bytes)
                        .map_err(|_| err(offset, "property name capacity"))?;
                    let dst = self.slot()?;
                    self.emit(I::PropertyGet { dst, object: array, name })?;
                    dst
                } else if let string_literal::Access::Offset(raw_key) = interpolation.access {
                    let value = match crate::ArrayKey::bytes(raw_key).as_int() {
                        Some(index) => Value::Int(index),
                        None => Value::Bytes(ByteString::from_bytes(raw_key, self.limits.string_bytes)
                            .map_err(|_| err(offset, "interpolation key capacity"))?),
                    };
                    let key = self.constant(value)?;
                    let dst = self.slot()?;
                    self.emit(I::ArrayGet { dst, array, key })?;
                    dst
                } else {
                    array
                };
                let part=if self.handlers.is_some()&&!self.in_method{
                    self.diagnostic_event(execution::DiagnosticEvent::Interpolation,part,None,offset)?
                }else{part};
                parts.push(part);
            }
        }
        let dst = self.slot()?;
        self.emit(I::Interpolate { dst, parts })?;
        Ok(dst)
    }
    // Compile a lazy, ordered dispatch. The subject expression is emitted
    // once. A simple variable remains a live register, as in Zend's match.
    fn match_expression(&mut self,d:usize,site:usize)->Result<usize,CompileError>{
        self.depth(d)?;self.expect(K::Lp)?;
        let subject=self.expr(0,d+1)?;self.expect(K::Rp)?;self.expect(K::Lb)?;
        let dst=self.slot()?;
        let mut exits=Vec::new();let mut fallback=None;
        while !self.eat(K::Rb){
            if self.eat(K::Default){
                if fallback.is_some(){return Err(self.error("duplicate match default"));}
                self.eat(K::Comma);
                self.expect(K::Arrow)?;
                // Default is considered only after all ordinary conditions.
                let skip=self.emit(I::Jump{target:0})?;
                fallback=Some(self.code.len());
                let src=self.expr(0,d+1)?;self.emit(I::Copy{dst,src})?;
                let exit=self.emit(I::Jump{target:0})?;
                crate::memory::reserve(&mut exits,1,self.limits.instructions).map_err(|_|self.error("match exit capacity"))?;exits.push(exit);
                self.patch(skip)?;
            }else{
                let mut hits=Vec::new();
                loop{
                    let right=self.expr(0,d+1)?;let test=self.slot()?;
                    self.emit(I::Binary{dst:test,op:Op::StrictEq,left:subject,right})?;
                    let miss=self.emit(I::JumpIfFalse{src:test,target:0})?;
                    let hit=self.emit(I::Jump{target:0})?;
                    crate::memory::reserve(&mut hits,1,self.limits.instructions).map_err(|_|self.error("match arm capacity"))?;hits.push(hit);
                    self.patch(miss)?;
                    if !self.eat(K::Comma)||self.cur().k==K::Arrow{break;}
                }
                self.expect(K::Arrow)?;
                let skip=self.emit(I::Jump{target:0})?;
                for hit in hits{self.patch(hit)?;}
                let src=self.expr(0,d+1)?;self.emit(I::Copy{dst,src})?;
                let exit=self.emit(I::Jump{target:0})?;
                crate::memory::reserve(&mut exits,1,self.limits.instructions).map_err(|_|self.error("match exit capacity"))?;exits.push(exit);
                self.patch(skip)?;
            }
            if self.eat(K::Rb){break;}
            self.expect(K::Comma)?;
        }
        if let Some(target)=fallback{self.emit(I::Jump{target})?;}
        else{self.emit_at(I::MatchFailure { subject }, site, 0)?;}
        for exit in exits{self.patch(exit)?;}
        Ok(dst)
    }
    fn property_name(&mut self)->Result<ByteString,CompileError>{
        let t=self.take();let K::Name(n)=t.k else{return Err(err(t.pos,"expected static property name"));};
        ByteString::from_bytes(n,self.limits.string_bytes).map_err(|_|err(t.pos,"property name capacity"))
    }
    // Only rewrite the producer chain of the final value. Index expressions
    // and other computations retain their ordinary (non-quiet) semantics.
    fn quietify(&mut self,start:usize,mut wanted:usize,chain:&Chain,mode:QuietMode){
        let terminal = wanted;
        let property_mode = |slot| match (mode,slot==terminal) {
            (QuietMode::Isset,true) => execution::QuietPropertyMode::Isset,
            (QuietMode::Empty,true) => execution::QuietPropertyMode::Empty,
            _ => execution::QuietPropertyMode::Value,
        };
        let quiet_variable_chain = mode != QuietMode::Coalesce
            && matches!(chain.last, AccessKind::Property | AccessKind::Dimension);
        let mut guards = chain.guards.iter().rev().peekable();
        for (pc,i) in self.code[start..].iter_mut().enumerate().rev(){
            let pc = start + pc;
            if guards.peek().is_some_and(|guard|guard.pc == pc) {
                let Some(guard)=guards.next() else { continue; };
                // A quiet fetch follows the read path, not argument expressions.
                // A nullsafe method guard on a direct CV can also participate
                // when the call feeds coalesce or a terminal quiet property.
                if let I::NullsafeCheck{dst,src}=i {
                    if *src==wanted || (guard.named_receiver && quiet_variable_chain)
                        || (guard.method && guard.named_receiver && guard.result==wanted
                            && (mode!=QuietMode::Empty || wanted!=terminal)) {
                        *i=I::Presence{dst:*dst,src:*src,empty:false};
                    }
                }
                continue;
            }
            let next=match i {
                I::DiagnosticPrepare{base,event,..} if *base==wanted && matches!(event,execution::DiagnosticEvent::Read)=>{
                    *event=execution::DiagnosticEvent::Quiet;
                    None
                }
                I::ElementPathGet{dst,array,parent,key,..} if *dst==wanted=>Some((I::ElementPathGet{dst:*dst,array:*array,parent:*parent,key:*key,quiet:true},*array)),
                I::ArrayGet{dst,array,key} if *dst==wanted=>Some((I::QuietArrayGet{dst:*dst,array:*array,key:*key},*array)),
                I::PropertyGet{dst,object,name} if *dst==wanted=>Some((I::QuietPropertyGet{dst:*dst,object:*object,name:name.share(),mode:property_mode(*dst)},*object)),
                I::ComputedRead{dst,object,key,..} if *dst==wanted&&self.php_diagnostics=>Some((I::ComputedRead{dst:*dst,object:*object,key:*key,quiet:Some(property_mode(*dst))},*object)),
                _=>None,
            };
            if let Some((instruction,base))=next{*i=instruction;wanted=base;}
        }
    }
    fn isset_expression(&mut self,d:usize)->Result<usize,CompileError>{
        self.depth(d)?;self.expect(K::Lp)?;let dst=self.slot()?;let mut exits=Vec::new();
        loop {
            let start=self.code.len();
            let mut chain=Chain::default();
            let (src,last)=self.isset_operand(d+1,&mut chain)?;
            if last==AccessKind::Method{return Err(self.error("isset requires a variable or property"));}
            self.quietify(start,src,&chain,QuietMode::Isset);
            self.finish_nullsafe(src,&mut chain)?;
            self.emit(I::Presence{dst,src,empty:false})?;
            if !self.eat(K::Comma){break;}
            let exit=self.emit(I::JumpIfFalse{src:dst,target:0})?;
            crate::memory::reserve(&mut exits,1,self.limits.instructions).map_err(|_|self.error("isset capacity"))?;exits.push(exit);
        }
        self.expect(K::Rp)?;for exit in exits{self.patch(exit)?;}Ok(dst)
    }
    fn isset_operand(&mut self,d:usize,chain:&mut Chain)->Result<(usize,AccessKind),CompileError>{
        self.depth(d)?;
        let (root,inner)=if self.eat(K::Lp){
            let inner=self.isset_operand(d+1,chain)?;
            self.expect(K::Rp)?;
            inner
        }else{(self.named_slot()?,AccessKind::Base)};
        let (value,last)=self.postfix_access(root,d,chain,true)?;
        Ok((value,if last==AccessKind::Base{inner}else{last}))
    }
    fn instance_type(&mut self) -> Result<execution::InstanceType, CompileError> {
        use execution::InstanceType;
        self.eat(K::NamespaceSeparator);
        let token = self.take();
        let K::Name(name) = token.k else {
            return Err(err(token.pos, "instanceof requires a literal class name"));
        };
        if name.eq_ignore_ascii_case(b"self") || name.eq_ignore_ascii_case(b"parent")
            || self.cur().k == K::NamespaceSeparator
        {
            return Err(err(token.pos, "instanceof scope or namespace unsupported"));
        }
        if name.eq_ignore_ascii_case(b"stdClass") { return Ok(InstanceType::StdClass); }
        if self.linking && [b"Generator".as_slice(),b"Iterator",b"Traversable"].iter().any(|s|name.eq_ignore_ascii_case(s))
            && !self.class_plans.iter().any(|c|c.name.eq_ignore_ascii_case(name)){return Ok(InstanceType::Generator)}
        let builtin = execution::CatchTypes::for_class(name);
        if builtin != execution::CatchTypes::default() {
            return Ok(InstanceType::Throwable(builtin));
        }
        Ok(self.class_plans.iter().position(|plan| plan.name.eq_ignore_ascii_case(name))
            .map_or(InstanceType::Absent, InstanceType::User))
    }

    fn expr(&mut self,min:u8,d:usize)->Result<usize,CompileError>{
        let mut chain=Chain::default();
        let value=self.expr_pending(min,d,&mut chain)?;
        self.finish_nullsafe(value,&mut chain)?;
        Ok(value)
    }
    // A transparent parenthesized postfix expression shares its pending null
    // exits. Every value-consuming expression closes its own chain first.
    fn expr_pending(&mut self,min:u8,d:usize,chain:&mut Chain)->Result<usize,CompileError>{
        self.depth(d)?;
        let start=self.code.len();
        // PHP admits assignment as a prefix operand even inside a tighter
        // infix RHS (e.g. $a + $b = 3). Its own RHS stops at word logic.
        let assignment=matches!(self.cur().k,K::Var(_)) && self.assignment_ahead(self.at+1);
        let pattern=self.destructure_ahead()?;
        let mut left=if let Some(end)=pattern {
            self.destructure_assignment(end,d+1)?
        } else if assignment {
            let root=self.named_slot()?;self.assignment_expression(root,d+1)?
        } else if self.eat(K::Lp) {
            let value=self.expr_pending(0,d+1,chain)?;
            self.expect(K::Rp)?;
            value
        } else {self.prefix(d)?};
        if !assignment && pattern.is_none() {
            (left,_)=self.postfix_access(left,d+1,chain,false)?;
        }
        let mut last_nonassoc=0;
        loop {
            let k=self.cur().k;
            if k == K::InstanceOf {
                let power = prec::INSTANCE_OF;
                if power < min { break; }
                if last_nonassoc == power { return Err(self.error("chained instanceof requires parentheses")); }
                self.finish_nullsafe(left,chain)?;
                self.take();
                let dst = self.slot()?;
                if matches!(self.cur().k,K::Var(_)) {
                    let rhs=self.named_slot()?;
                    self.emit(I::Relation{dst,src:left,rhs,strict:false,allow_string:false,dynamic:true})?;
                }else{
                    let target = self.instance_type()?;
                    self.emit(I::InstanceOf { dst, src: left, target })?;
                }
                left = dst;
                last_nonassoc = power;
                continue;
            }
            // PHP 8 full ternary is non-associative; explicit parentheses may nest it.
            // Short ternary also uses the original value, not its truth conversion.
            if k==K::Coalesce {
                let p=prec::COALESCE;if p<min{break;}
                self.take();self.quietify(start,left,chain,QuietMode::Coalesce);self.finish_nullsafe(left,chain)?;let dst=self.slot()?;let test=self.slot()?;
                self.emit(I::Presence{dst:test,src:left,empty:false})?;
                let fallback=self.emit(I::JumpIfFalse{src:test,target:0})?;
                self.emit(I::Copy{dst,src:left})?;let end=self.emit(I::Jump{target:0})?;self.patch(fallback)?;
                let right=self.expr(p,d+1)?;self.emit(I::Copy{dst,src:right})?;self.patch(end)?;
                left=dst;last_nonassoc=0;continue;
            }
            if k==K::Question {
                let p=prec::TERNARY;if p<min {break;}
                let short=self.ts.get(self.at+1).is_some_and(|t|t.k==K::Colon);
                if last_nonassoc==p || (last_nonassoc==prec::SHORT_TERNARY && !short) {return Err(self.error("chained ternary requires parentheses"));}
                self.finish_nullsafe(left,chain)?;
                self.take();let dst=self.slot()?;
                let no=self.emit(I::JumpIfFalse{src:left,target:0})?;
                let yes=if self.cur().k==K::Colon {left}else{self.expr(0,d+1)?};
                self.expect(K::Colon)?;
                self.emit(I::Copy{dst,src:yes})?;
                let end=self.emit(I::Jump{target:0})?;self.patch(no)?;
                let other=self.expr(p+1,d+1)?;
                self.emit(I::Copy{dst,src:other})?;self.patch(end)?;
                left=dst;last_nonassoc=if short {prec::SHORT_TERNARY}else{p};continue;
            }
            // Logical operators compile to branches, never eager evaluation.
            if k==K::WordXor {
                let p=prec::WORD_XOR;if p<min{break;}
                self.finish_nullsafe(left,chain)?;
                self.take();let right=self.expr(p+1,d+1)?;
                // Unlike &&/||, xor evaluates both operands. A live variable
                // is read after RHS side effects, just like other binary ops.
                let a=self.slot()?;let b=self.slot()?;let dst=self.slot()?;
                self.emit(I::Truth{dst:a,src:left,negate:false})?;
                self.emit(I::Truth{dst:b,src:right,negate:false})?;
                self.emit(I::Binary{dst,op:Op::StrictNe,left:a,right:b})?;
                left=dst;last_nonassoc=0;continue;
            }
            if matches!(k,K::And|K::Or|K::WordAnd|K::WordOr) {
                let p=prec::logical(k); if p<min {break;}
                self.finish_nullsafe(left,chain)?;
                self.take(); let dst=self.slot()?;
                self.emit(I::Truth{dst,src:left,negate:false})?;
                let branch=self.emit(I::JumpIfFalse{src:dst,target:0})?;
                let skip=if matches!(k,K::Or|K::WordOr) {let j=self.emit(I::Jump{target:0})?;self.patch(branch)?;Some(j)}else{None};
                let right=self.expr(p+1,d+1)?;
                self.emit(I::Truth{dst,src:right,negate:false})?;
                self.patch(skip.unwrap_or(branch))?;
                left=dst; last_nonassoc=0; continue;
            }
            let Some((op,p))=prec::binary(k) else{break;};
            if p<min {break;}
            if matches!(p,prec::EQUALITY|prec::RELATIONAL) && last_nonassoc==p {return Err(self.error("chained comparison unsupported"));}
            last_nonassoc=if matches!(p,prec::EQUALITY|prec::RELATIONAL) {p}else{0};
            self.finish_nullsafe(left,chain)?;
            self.take();let right=self.expr(if k==K::Pow {p}else{p+1},d+1)?;let dst=self.slot()?;
            self.emit(I::Binary{dst,op,left,right})?;left=dst;
        } Ok(left)
    }
    fn symbol(&mut self,name:&'a [u8])->Result<usize,CompileError>{self.symbol_in(name,None)}
    fn symbol_in(&mut self,name:&'a [u8],class:Option<usize>)->Result<usize,CompileError>{
        if let Some(i)=self.symbols.iter().position(|s|s.class==class&&s.name.eq_ignore_ascii_case(name)){return Ok(i);}
        crate::memory::reserve(&mut self.symbols,1,MAX_FUNCTIONS).map_err(|_|self.error("function capacity"))?;
        let i=self.symbols.len(); self.symbols.push(Symbol{declaration_line:0,closure_variadic:false,closure_identity:None,parameter_defaults:Vec::new(),return_type:None,name,source_name:name,sites:Vec::new(),class,function:None,variables:Vec::new()}); Ok(i)
    }
    fn new_object(&mut self, depth: usize) -> Result<usize, CompileError> {
        let global = self.eat(K::NamespaceSeparator);
        let token = self.take();
        let K::Name(name) = token.k else {
            return Err(err(token.pos, "expected static class name"));
        };
        if name.eq_ignore_ascii_case(b"Closure") && self.php_diagnostics {
            if self.eat(K::Lp){self.expect(K::Rp)?;}
            let message=ByteString::from_bytes(b"Instantiation of class Closure is not allowed",self.limits.string_bytes).map_err(|_|self.error("message capacity"))?;
            self.emit_at(I::StaticConstructorFault{message:Some(message)},token.pos,0)?;
            return self.constant(Value::Null)
        }
        if name == b"\0FiberError" && self.linking {
            return self.new_throwable(execution::ThrowableClass::FiberError,depth,token.pos);
        }
        if name.eq_ignore_ascii_case(b"FiberError"){
            if self.eat(K::Lp){self.expect(K::Rp)?;}
            let message=ByteString::from_bytes(br#"The "FiberError" class is reserved for internal use and cannot be manually instantiated"#,self.limits.string_bytes).map_err(|_|err(token.pos,"constructor message capacity"))?;
            self.emit_at(I::StaticConstructorFault{message:Some(message)},token.pos,0)?;
            return self.constant(Value::Null)
        }
        if name.eq_ignore_ascii_case(b"Generator") && self.php_diagnostics {
            if self.eat(K::Lp){self.expect(K::Rp)?;}
            let message=ByteString::from_bytes(b"The \"Generator\" class is reserved for internal use and cannot be manually instantiated",self.limits.string_bytes).map_err(|_|err(token.pos,"constructor message capacity"))?;
            self.emit_at(I::StaticConstructorFault{message:Some(message)},token.pos,0)?;
            return self.constant(Value::Null);
        }
        if let Some(class) = execution::ThrowableClass::named(name) {
            return self.new_throwable(class, depth, token.pos);
        }
        if global { return Err(err(token.pos, "qualified construction unsupported")); }
        if name.eq_ignore_ascii_case(b"stdClass") {
            if self.eat(K::Lp) {
                if self.linking {
                    let args=self.bind_arguments(&[None;MAX_ARGS],0,None,depth)?;
                    for slot in args.into_iter().flatten(){ self.emit(I::Clear { slot })?; }
                } else {
                    self.expect(K::Rp)?;
                }
            } else if matches!(self.cur().k, K::Member | K::NullsafeMember | K::Ls) {
                return Err(self.error("unparenthesized new followed by access unsupported"));
            }
            let dst = self.slot()?;
            self.emit(I::ObjectNew { dst })?;
            return Ok(dst);
        }

        let class = self.class_plans.iter().position(|class| class.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| err(token.pos, "unknown class"))?;
        let noninstantiable=matches!(self.class_plans[class].kind,execution::class_authority::Kind::Interface|execution::class_authority::Kind::Abstract);
        let constructor = classes::resolve_method(&self.class_plans, class, execution::classes::CONSTRUCTOR_NAME)
            .map(|(owner, method)| (owner, method.name, method.params, method.ref_mask, method.names, method.defaults));
        let parenthesized = self.eat(K::Lp);
        if !parenthesized && matches!(self.cur().k, K::Member | K::NullsafeMember | K::Ls) {
            return Err(self.error("unparenthesized new followed by access unsupported"));
        }
        let instance = self.slot()?;
        self.emit(I::ClassNew { dst: instance, class })?;
        if noninstantiable {
            if parenthesized && !self.eat(K::Rp) {
                let arguments=self.slot()?; self.emit(I::ArrayNew {dst:arguments})?;
                self.bind_arguments(&[],0,Some(arguments),depth)?;
            }
        } else if let Some((owner, name, count, ref_mask, names, defaults)) = constructor {
            let bound = if parenthesized {
                self.bind_arguments(&names[..count], ref_mask >> 1, None, depth)?
            } else {
                [None; MAX_ARGS]
            };
            let (args, supplied) = self.fill_defaults(&bound[..count], &defaults, Some(instance))?;
            let mut clear = [0; MAX_ARGS];
            clear[..args.len()].copy_from_slice(&args);
            let arg_count = args.len();
            let function = self.symbol_in(name, Some(owner))?;
            // The instance stays in the caller's temporary, which the VM
            // traces while arguments or the constructor execute nested calls.
            let ignored = self.slot()?;
            self.emit_at(I::MethodCall { dst: ignored, class, function, args }, token.pos, supplied)?;
            self.emit(I::Clear { slot: ignored })?;
            for &slot in &clear[1..arg_count] {
                self.emit(I::Clear { slot })?;
            }
        } else if parenthesized {
            self.expect(K::Rp)?;
        }
        if self.destructors && classes::resolve_method(&self.class_plans,class,b"__destruct").is_some(){
            // Construction failure bypasses this point.
            self.emit(I::TrackDestructor{src:instance})?;
        }
        Ok(instance)
    }

    fn positional_method_args(
        &mut self,
        receiver: usize,
        max_count: usize,
        depth: usize,
    ) -> Result<Vec<usize>, CompileError> {
        let mut args = Vec::new();
        args.try_reserve_exact(max_count + 1).map_err(|_| self.error("method argument reservation"))?;
        args.push(receiver);
        if !self.eat(K::Rp) {
            loop {
                if args.len() > max_count { return Err(self.error("method argument count")); }
                let src = self.expr(0, depth + 1)?;
                let dst = self.slot()?;
                self.capture_argument(dst,src)?;
                args.push(dst);
                if self.eat(K::Rp) { break; }
                self.expect(K::Comma)?;
                if self.eat(K::Rp) { break; }
            }
        }
        Ok(args)
    }

    // Capture the actual object before argument side effects. MethodNamedCall
    // reuses the normal visibility, frame, and result checks for __call.
    fn missing_method(&mut self,receiver:usize,member:&[u8],site:usize,depth:usize)->Result<usize,CompileError>{
        self.expect(K::Lp)?;
        let object=if self.in_method && receiver==0{0}else{self.slot()?};
        let name=self.class_identifier(b"__call",true)?;
        self.emit(I::MethodNamedReceiver{dst:object,src:receiver,name:name.share()})?;
        let key=ByteString::from_bytes(member,self.limits.string_bytes).map_err(|_|err(site,"method name capacity"))?;
        let key=self.constant(Value::Bytes(key))?;
        let table=self.slot()?;
        self.emit(I::ArrayNew{dst:table})?;
        self.bind_arguments(&[],0,Some(table),depth)?;
        let mut args=Vec::new();
        crate::memory::reserve(&mut args,3,MAX_ARGS).map_err(|_|err(site,"magic arguments"))?;
        args.extend([object,key,table]);
        let dst=self.slot()?;
        self.emit_at(I::MethodNamedCall{dst,name,args},site,2)?;
        for slot in [object,key,table]{
            if slot!=receiver{self.emit(I::Clear{slot})?;}
        }
        Ok(dst)
    }
    fn closure_binding(&mut self, receiver:usize, invoke:bool, depth:usize, site:usize)->Result<usize,CompileError>{
        let captured=self.slot()?;
        self.emit(I::Copy{dst:captured,src:receiver})?;
        self.expect(K::Lp)?;
        let mut args=self.positional_method_args(captured,if invoke{MAX_ARGS-1}else{2},depth)?;
        if args.len()<2{return Err(self.error("missing closure receiver"))}
        let bound=self.slot()?;
        let object=args[1];
        let scope=if invoke{None}else{args.get(2).copied()};
        self.emit_at(I::BindClosure{dst:bound,closure:captured,object,scope,invoke},site,args.len()-1)?;
        for slot in [Some(captured),Some(object),scope].into_iter().flatten(){self.emit(I::Clear{slot})?;}
        if !invoke{return Ok(bound)}
        args.drain(..2);
        let result=self.constant(Value::Null)?;
        let guard=self.emit(I::JumpIfFalse{src:bound,target:0})?;
        let supplied=args.len();
        self.emit_at(I::DynamicCall{dst:result,callable:bound,args},site,supplied)?;
        self.patch(guard)?;
        self.emit(I::Clear{slot:bound})?;
        Ok(result)
    }
    fn method_call(&mut self,receiver:usize,name:&[u8],d:usize)->Result<usize,CompileError>{
        self.depth(d)?;
        let site = self.ts[self.at.saturating_sub(1)].pos;
        if self.php_diagnostics && name.eq_ignore_ascii_case(b"__invoke") && self.ts.windows(2).any(|w|w[0].k==K::Function && w[1].k==K::Lp){
            return self.dynamic_function_call(receiver,d+1,site);
        }
        if name.eq_ignore_ascii_case(execution::classes::CONSTRUCTOR_NAME) &&
            !(self.linking && self.class_plans.len()==1 && matches!(self.class_plans[0].name,b"Deprecated"|b"Fiber")) {
            return Err(self.error("direct constructor call unsupported"));
        }
        // A static homonym of a private instance method must not accidentally resolve to
        // the old inherited instance descriptor. Receiver types are not inferred
        // here, so keep this object-call name outside the module's domain.
        let static_private_homonym = self.class_plans.iter().any(|plan| {
            plan.methods.iter().any(|method| {
                method.is_static && method.name.eq_ignore_ascii_case(name)
                    && plan.parent.is_some_and(|parent| {
                        classes::resolve_method(&self.class_plans, parent, name)
                            .is_some_and(|(_, inherited)| !inherited.is_static
                                && inherited.visibility == execution::class_authority::Visibility::Private)
                    })
            })
        });
        if static_private_homonym {
            return Err(self.error("static method via object with inherited private homonym unsupported"));
        }
        let mut accepted_counts = [false; MAX_ARGS];
        let mut matches = self.class_plans.iter().enumerate()
            .flat_map(|(class, plan)| plan.methods.iter().map(move |method| (class, method)))
            .filter(|(_, method)| !method.is_static && !method.is_abstract && method.name.eq_ignore_ascii_case(name))
            .map(|(class, method)| (class, method.name, method.required, method.params, method.names, method.defaults));
        let throwable_method = execution::classes::ThrowableMethod::named(name).is_some();
        let first = matches.next();
        if first.is_none() && !throwable_method {
            // A public static method can be reached through an object. Use
            // the runtime callable resolver so the receiver selects the class.
            if self.linking && self.php_diagnostics && self.class_plans.iter().any(|plan|
                plan.methods.iter().any(|m|m.is_static && !m.is_abstract &&
                    m.visibility==execution::class_authority::Visibility::Public && m.name.eq_ignore_ascii_case(name))){
                let target=self.slot()?;
                let member=self.constant(Value::Bytes(self.class_identifier(name,false)?))?;
                self.emit(I::ArrayNew{dst:target})?;
                self.emit(I::ArraySet{array:target,key:None,src:receiver})?;
                self.emit(I::ArraySet{array:target,key:None,src:member})?;
                let dst=self.dynamic_function_call(target,d+1,site)?;
                self.emit(I::Clear{slot:target})?;
                return Ok(dst)
            }
            if self.linking && self.class_plans.iter().any(|p|p.methods.iter().any(|m|m.name.eq_ignore_ascii_case(b"__call") && !m.is_static && m.params==2)){
                return self.missing_method(receiver,name,site,d);
            }
            // A missing method is a runtime failure. The nullsafe guard
            // must be able to skip both the lookup and all operand effects.
            if self.php_diagnostics && self.linking {
                if name.eq_ignore_ascii_case(b"bindTo")||name.eq_ignore_ascii_case(b"call"){
                    return self.closure_binding(receiver,name.eq_ignore_ascii_case(b"call"),d,site);
                }
                if name.eq_ignore_ascii_case(b"__invoke") && self.ts.iter().any(|t|matches!(t.k,K::Function|K::Fn)){
                    return self.dynamic_function_call(receiver,d+1,site);
                }
                let key=self.class_identifier(name,false)?;
                self.expect(K::Lp)?;
                self.emit_at(I::MissingMethod{receiver,name:key},site,0)?;
                if !self.eat(K::Rp){
                    let array=self.slot()?;
                    self.emit(I::ArrayNew{dst:array})?;
                    self.bind_arguments(&[],0,Some(array),d)?;
                }
                return self.constant(Value::Null);
            }
            return Err(self.error("unknown static instance method"));
        }
        accepted_counts[0] = throwable_method;
        let mut max_count = 0;
        let restricted=self.class_plans.iter().flat_map(|p|p.methods.iter()).any(|m|m.name.eq_ignore_ascii_case(name) && m.visibility!=execution::class_authority::Visibility::Public);
        let mut shared_name = throwable_method || restricted;
        if let Some((_, _, required, params, _, _)) = first {
            accepted_counts[required..=params].fill(true);
            max_count = params;
        }
        for (_, _, required, params, _, _) in matches {
            accepted_counts[required..=params].fill(true);
            max_count = max_count.max(params);
            shared_name = true;
        }
        let scoped=self.in_method && (!self.linking || receiver==0);
        if scoped && receiver!=0 { return Err(self.error("method receiver outside immutable this domain")); }
        if scoped || (self.php_diagnostics && first.is_some_and(|f|f.2>0) && self.ts.get(self.at+1).is_some_and(|t|t.k==K::Rp)) { shared_name=true; }
        let object=if scoped {receiver}else{self.slot()?};
        // Resolve and retain the receiver before evaluating arguments.
        let named = if shared_name || self.in_method {
            let name = self.class_identifier(name, true)?;
            self.emit(I::MethodNamedReceiver { dst: object, src: receiver, name: name.share() })?;
            Some(name)
        } else {
            let (class, _, _, _, _, _) = first.ok_or_else(|| self.error("unknown static instance method"))?;
            self.emit(I::MethodReceiver { dst: object, src: receiver, class })?;
            None
        };
        self.expect(K::Lp)?;
        let (args, supplied) = if named.is_some() {
            let args = self.positional_method_args(object, max_count, d)?;
            let supplied = args.len() - 1;
            if !accepted_counts[supplied] && !(self.php_diagnostics && supplied==0 && !throwable_method) { return Err(self.error("method argument count")); }
            (args, supplied)
        } else {
            let (_, _, _, count, names, defaults) = first.ok_or_else(|| self.error("unknown static instance method"))?;
            let bound = self.bind_arguments(&names[..count], 0, None, d)?;
            self.fill_defaults(&bound[..count], &defaults, Some(object))?
        };
        let mut clear = [0; MAX_ARGS];
        clear[..args.len()].copy_from_slice(&args);
        let arg_count = args.len();
        let dst = self.slot()?;
        if let Some(name) = named {
            self.emit_at(I::MethodNamedCall { dst, name, args }, site, supplied)?;
        } else {
            let (class, declared_name, _, _, _, _) = first.ok_or_else(|| self.error("unknown static instance method"))?;
            let function = self.symbol_in(declared_name, Some(class))?;
            self.emit_at(I::MethodCall { dst, class, function, args }, site, supplied)?;
        }
        for &slot in &clear[usize::from(scoped)..arg_count] { self.emit(I::Clear { slot })?; }
        Ok(dst)
    }
    fn class_metadata(&mut self,cost:usize)->Result<(),CompileError>{
        self.class_metadata_left=self.class_metadata_left.checked_sub(cost).ok_or_else(||self.error("class metadata limit"))?;Ok(())
    }
    fn class_identifier(&self,n:&[u8],lower:bool)->Result<ByteString,CompileError>{
        if n.len()>execution::MAX_CLASS_NAME||n.len()>self.limits.string_bytes||!execution::classes::identifier(n){return Err(self.error("class member name limit"));}
        ByteString::from_byte_fn(n.len(),self.limits.string_bytes,|i|if lower{n[i].to_ascii_lowercase()}else{n[i]}).map_err(|_|self.error("class name reservation"))
    }
    fn qualified_class_identifier(&self,n:&[u8],lower:bool)->Result<ByteString,CompileError>{
        if n.len()>execution::MAX_CLASS_NAME||n.len()>self.limits.string_bytes||!execution::classes::qualified_identifier(n){return Err(self.error("class name limit"));}
        ByteString::from_byte_fn(n.len(),self.limits.string_bytes,|i|if lower{n[i].to_ascii_lowercase()}else{n[i]}).map_err(|_|self.error("class name reservation"))
    }
    fn class_declaration(&mut self)->Result<(),CompileError>{
        use execution::class_authority::{Field, Kind, TypeInfo, Visibility};
        self.eat(K::Readonly);
        let kind = if self.eat(K::Abstract) { self.eat(K::Readonly); self.expect(K::Class)?; Kind::Abstract }
            else if self.eat(K::Final) { self.eat(K::Readonly); self.expect(K::Class)?; Kind::Final }
            else if self.eat(K::Interface) { Kind::Interface }
            else { self.expect(K::Class)?; Kind::Concrete };
        let t=self.take();let K::Name(n)=t.k else{return Err(err(t.pos,"expected class name"));};
        let class=self.classes.len();
        if !self.class_plans.get(class).is_some_and(|p|p.name==n){return Err(err(t.pos,"class predeclaration mismatch"));}
        let name=self.qualified_class_identifier(n,true)?;
        self.class_metadata(execution::classes::class_name_cost(&name,self.limits).map_err(|_|self.error("class name metadata"))?)?;
        let mut descriptor = execution::Class { name, properties: Vec::new(), methods: Vec::new() };
        let plan=&self.class_plans[class];
        if plan.kind!=kind || plan.opening<self.at { return Err(err(t.pos,"class declaration plan mismatch")); }
        let parent=plan.parent;
        let readonly_class=plan.readonly;
        if parent.is_some_and(|i|self.class_plans[i].readonly!=readonly_class){return Err(err(t.pos,"readonly inheritance mismatch"));}
        let dynamic=plan.dynamic || parent.is_some_and(|i|self.type_infos[i].dynamic);
        if dynamic && readonly_class{return Err(err(t.pos,"dynamic readonly class"));}
        let interfaces=plan.interfaces;
        let constructor=classes::resolve_method(&self.class_plans,class,execution::classes::CONSTRUCTOR_NAME).filter(|(_,m)|!m.is_abstract).map(|(owner,m)|(owner,m.visibility));
        self.at=plan.opening; // Header grammar, names and graph have been verified by plans().
        self.expect(K::Lb)?;
        let mut fields=Vec::new();
        if let Some(parent) = parent {
            let inherited = &self.classes[parent];
            crate::memory::reserve(&mut fields,inherited.properties.len(),execution::MAX_CLASS_PROPERTIES).map_err(|_|self.error("inherited field metadata capacity"))?;
            for (i,_) in inherited.properties.iter().enumerate() {
                fields.push(self.type_infos[parent].fields.get(i).copied().unwrap_or(Field {slot:i as u8,readonly:false,owner:parent,prototype_owner:parent,visibility:Visibility::Public,setter:None,contract:None}));
            }
            let mut cost = 0usize;
            for (key, value) in &inherited.properties {
                cost = cost.checked_add(execution::classes::linked_property_cost(key, value, self.limits,true)
                    .map_err(|_| self.error("inherited property metadata"))?)
                    .ok_or_else(|| self.error("class metadata limit"))?;
                crate::memory::reserve(&mut descriptor.properties, 1, execution::MAX_CLASS_PROPERTIES)
                    .map_err(|_| self.error("inherited property capacity"))?;
                descriptor.properties.push((key.share(), value.share()));
            }
            // The method table stores body indices. Each body is still owned by
            // its declaring class and is shared by every inheriting descriptor.
            for (key, method) in inherited.methods.iter().map(|method| (&method.name, method)) {
                cost = cost.checked_add(execution::classes::name_cost(key, self.limits)
                    .map_err(|_| self.error("inherited method metadata"))?)
                    .ok_or_else(|| self.error("class metadata limit"))?;
                crate::memory::reserve(&mut descriptor.methods, 1, execution::MAX_CLASS_METHODS)
                    .map_err(|_| self.error("inherited method capacity"))?;
                descriptor.methods.push(execution::Method { name: key.share(), function: method.function });
            }
            self.class_metadata(cost)?;
        }
        let mut declared_properties = Vec::new();
        while !self.eat(K::Rb){
            let mut modifiers=classes::Modifiers::default();
            loop {
                match modifiers.setter(&self.ts,self.at) {
                    Ok(true)=>{self.at+=4;continue},
                    Err(error)=>return Err(classes::modifier_error(error,self.php_diagnostics,&mut self.declaration)),
                    Ok(false)=>{}
                }
                match modifiers.add(self.cur().k,self.cur().pos) {
                    Ok(true)=>{self.take();},
                    Ok(false)=>break,
                    Err(error)=>return Err(classes::modifier_error(error,self.php_diagnostics,&mut self.declaration)),
                }
            }
            let visibility=modifiers.visibility.unwrap_or(Visibility::Public);
            let is_static=modifiers.is_static;
            if modifiers.setter.is_some() && self.cur().k==K::Function {return Err(self.error("setter visibility requires a property"));}
            if self.cur().k==K::Function{
                let Some(Token{k:K::Name(n),..})=self.ts.get(self.at+1).copied() else{return Err(self.error("expected method name"));};
                let method=self.class_plans[class].methods.iter().find(|m|m.declaration==self.at).ok_or_else(||self.error("method predeclaration mismatch"))?;
                if method.is_static!=is_static || method.visibility!=visibility || method.is_final!=modifiers.is_final
                    || method.is_abstract!=(modifiers.is_abstract || kind==Kind::Interface) { return Err(self.error("method modifier mismatch")); }
                if method.is_abstract {
                    let end=method.signature_end;
                    let signature_cost=32usize+method.name.len()+method.params*32+end-method.return_type_start();
                    let defaults=method.defaults;
                    let params=method.params;
                    self.class_metadata(signature_cost)?;
                    for token in defaults[..params].iter().flatten() {
                        self.declared_default(*token)?;
                    }
                    // The declaration linker parsed every type contract once,
                    // independently of any executable scalar method frame.
                    self.at=end; self.expect(K::Semi)?;
                    continue;
                }
                let name=self.class_identifier(n,true)?;
                self.class_metadata(execution::classes::name_cost(&name,self.limits).map_err(|_|self.error("method metadata"))?)?;
                let function=self.declaration_inner(Some(class), is_static)?;
                if !is_static {
                    if let Some(inherited) = descriptor.methods.iter_mut().find(|m| m.name.as_bytes() == name.as_bytes()) {
                        inherited.function = function;
                    } else {
                        crate::memory::reserve(&mut descriptor.methods, 1, execution::MAX_CLASS_METHODS)
                            .map_err(|_| self.error("class method capacity"))?;
                        descriptor.methods.push(execution::Method { name, function });
                    }
                }
                continue;
            }
            if is_static { return Err(self.error("static properties unsupported")); }
            if kind==Kind::Interface || modifiers.is_abstract || modifiers.is_final || (!modifiers.readonly && modifiers.visibility.is_none() && modifiers.setter.is_none()) { return Err(self.error("invalid property declaration modifiers")); }
            let contract=parameters::property_prefix(&self.ts,self.at).map(|(c,next)|{self.at=next;c});
            let readonly=readonly_class || modifiers.readonly;
            if readonly {
                if contract.is_none() || self.ts.get(self.at+1).is_some_and(|t|t.k==K::Assign){return Err(self.error("invalid readonly declaration"));}
                if visibility==Visibility::Public && modifiers.setter.is_none(){modifiers.setter=Some(Visibility::Protected);}
            }
            if modifiers.setter.is_some_and(|set|contract.is_none() || set.rank()>visibility.rank()) {return Err(self.error("invalid property set visibility"));}
            if contract.is_some_and(|c|c.kind==execution::ParameterKind::Null) { return Err(self.error("unsupported property type")); }
            loop{
                let t=self.take();let K::Var(n)=t.k else{return Err(err(t.pos,"expected untyped public property"));};
                let name=self.class_identifier(n,false)?;
                if declared_properties.contains(&n) { return Err(err(t.pos, "duplicate property")); }
                crate::memory::reserve(&mut declared_properties, 1, execution::MAX_CLASS_PROPERTIES)
                    .map_err(|_| self.error("declared property capacity"))?;
                declared_properties.push(n);
                if readonly && self.cur().k==K::Assign{return Err(self.error("readonly default"));}
                let mut value = if self.eat(K::Assign) {
                    if self.php_diagnostics {
                        let (value, end, work) = constant_expression::evaluate_property(self)?;
                        self.at = end;
                        self.default_work = work;
                        value
                    } else {
                        self.default_value()?
                    }
                } else if contract.is_some() {
                    Value::Undefined
                } else {
                    Value::Null
                };
                if let Some(ty)=contract {
                    if !matches!(value,Value::Undefined) && !ty.accepts_default(&value) {
                        if matches!(value,Value::Null) {
                            return Err(self.declaration_error(t.pos,false,&[b"Default value for property of type ",ty.name(),b" may not be null. Use the nullable type ?",ty.name(),b" to allow null default value"]));
                        }
                        return Err(self.declaration_error(t.pos,false,&[b"Cannot use ",parameters::default_kind(&value),b" as default value for property ",self.class_plans[class].name,b"::$",n,b" of type ",ty.name()]));
                    }
                    if ty.kind==execution::ParameterKind::Float { if let Value::Int(n)=value { value=Value::Float(n as f64); } }
                }
                self.class_metadata(execution::classes::linked_property_cost(&name,&value,self.limits,true).map_err(|_|self.error("property metadata"))?)?;
                let mut field=Field {slot:fields.len() as u8,readonly,owner:class,prototype_owner:class,visibility,setter:modifiers.setter,contract};
                // Private properties belong to the declaring scope. Preserve the
                // inherited slot and allocate a new one for the same spelling.
                let inherited = descriptor.properties.iter().rposition(|(key, _)| key.as_bytes() == n);
                if let Some(index) = inherited.filter(|&i| !self.php_diagnostics || fields[i].visibility != Visibility::Private) {
                    let previous=fields[index];
                    field.slot=previous.slot;
                    if previous.readonly!=readonly{return Err(err(t.pos,"readonly mismatch"));}
                    let at=self.ts[self.class_plans[class].declaration].pos;
                    let parent_name=self.class_plans[previous.owner].name;
                    if previous.setter==Some(Visibility::Private) && previous.visibility!=Visibility::Private {
                        return Err(self.declaration_error(at,false,&[b"Cannot override final property ",parent_name,b"::$",n]));
                    }
                    if previous.visibility==Visibility::Private { return Err(self.error("private property shadowing needs distinct owner slots")); }
                    let class_pos=self.ts[self.class_plans[class].declaration].pos;
                    if visibility.rank()<previous.visibility.rank() {
                        return Err(self.declaration_error(class_pos,false,&[b"Access level to ",self.class_plans[class].name,b"::$",n,b" must be ",previous.visibility.label(),b" (as in class ",self.class_plans[previous.owner].name,b")",if previous.visibility==Visibility::Protected {b" or weaker".as_slice()}else{b""}]));
                    }
                    if modifiers.setter.unwrap_or(visibility).rank()<previous.setter.unwrap_or(previous.visibility).rank() {
                        let protected=previous.setter==Some(Visibility::Protected);
                        return Err(self.declaration_error(at,false,&[b"Set access level of ",self.class_plans[class].name,b"::$",n,b" must be ",
                            if protected {b"protected(set)"}else{b"omitted"},b" (as in class ",parent_name,b")",if protected{b" or weaker"}else{b""}]));
                    }
                    if previous.contract.map(execution::ParameterType::name)!=contract.map(execution::ParameterType::name) {
                        return Err(if let Some(previous_type)=previous.contract {
                            self.declaration_error(class_pos,false,&[b"Type of ",self.class_plans[class].name,b"::$",n,b" must be ",previous_type.name(),b" (as in class ",self.class_plans[previous.owner].name,b")"])
                        } else {
                            self.declaration_error(class_pos,false,&[b"Type of ",self.class_plans[class].name,b"::$",n,b" must not be defined (as in class ",self.class_plans[previous.owner].name,b")"])
                        });
                    }
                    field.prototype_owner=previous.prototype_owner;
                    descriptor.properties[index].1=value;
                    fields[index]=field;
                } else {
                    crate::memory::reserve(&mut descriptor.properties, 1, execution::MAX_CLASS_PROPERTIES)
                        .map_err(|_| self.error("class property capacity"))?;
                    crate::memory::reserve(&mut fields,1,execution::MAX_CLASS_PROPERTIES).map_err(|_|self.error("field metadata capacity"))?;
                    descriptor.properties.push((name, value)); fields.push(field);
                }
                if !self.eat(K::Comma){break;}
            }
            self.expect(K::Semi)?;
        }
        crate::memory::reserve(&mut self.classes,1,execution::MAX_CLASSES).map_err(|_|self.error("class capacity"))?;
        descriptor.methods.sort_unstable_by(|a, b| a.name.as_bytes().cmp(b.name.as_bytes()));
        // Ordinary public, untyped modules retain their original lookup cost.
        if fields.iter().all(|f| f.visibility == Visibility::Public && f.contract.is_none())
            && descriptor.properties.iter().all(|(_, value)| !matches!(value, Value::Array(_)))
        {
            fields.clear();
        }
        else { self.class_metadata(fields.len().checked_mul(32).ok_or_else(||self.error("field metadata limit"))?)?; }
        crate::memory::reserve(&mut self.type_infos,1,execution::MAX_CLASSES).map_err(|_|self.error("type graph capacity"))?;
        self.type_infos.push(TypeInfo {declared:Vec::new(),readonly_class,dynamic,kind,interfaces,fields,constructor});
        self.classes.push(descriptor);Ok(())
    }
    fn var_dump(&mut self, depth: usize, site: usize) -> Result<usize, CompileError> {
        if self.cur().k == K::Rp { return Err(self.error("var_dump requires at least one argument")); }
        let mut args = Vec::new();
        loop {
            crate::memory::reserve(&mut args, 1, MAX_ARGS)
                .map_err(|_| self.error("var_dump argument capacity"))?;
            let first=self.code.len();
            let src = self.expr(0, depth + 1)?;
            // The receiver stays rooted by this frame. Borrow it for a single
            // argument, without copying an object into a scalar temporary.
            if self.linking && self.in_method && src==0 && self.immutable_this(src)
                && args.is_empty() && self.eat(K::Rp) {
                args.push(src);
                self.emit(I::VarDump {args})?;
                return self.constant(Value::Null)
            }
            let dst = self.slot()?;
            // Capture the value now. A fresh call result has no later
            // consumer once this snapshot owns it. Never clear a named CV.
            let ephemeral=(self.code[first..].iter().any(|i|matches!(i,I::ClassNew{dst,..}|I::ObjectNew{dst}|I::Cast{dst,kind:CastKind::Object,..} if *dst==src))
                || matches!(self.code.last(),Some(I::CloneObject{dst,..}) if *dst==src) || matches!(self.code.last(),Some(I::CloneCall{args,..}) if args.first()==Some(&src)) || self.linking && matches!(self.code.last(),Some(I::Call{dst,..}) if *dst==src)
                || self.code.iter().rev().skip_while(|i|matches!(i,I::Clear{..})).next()
                    .is_some_and(|i|matches!(i,I::MethodCall{dst,..}|I::MethodNamedCall{dst,..} if *dst==src)))
                && !self.vars.iter().any(|(_,s)|*s==src);
            self.emit(I::Copy { dst, src })?;
            if ephemeral {self.emit(I::Clear{slot:src})?;}
            args.push(dst);
            if self.eat(K::Rp) { break; }
            self.expect(K::Comma)?;
            if self.eat(K::Rp) { break; }
        }
        let mut captured = [0; MAX_ARGS];
        captured[..args.len()].copy_from_slice(&args);
        let count = args.len();
        // Capture all arguments before invoking user code. Resolve each hook
        // against its actual receiver, including inherited overrides.
        if self.linking && !self.in_method && self.class_plans.iter().any(|class|
            class.methods.iter().any(|m|m.name.eq_ignore_ascii_case(b"__debugInfo"))) {
            let dst = self.slot()?;
            for src in args {
                let mut one = Vec::new();
                crate::memory::reserve(&mut one,1,1).map_err(|_|self.error("debug receiver capacity"))?;
                one.push(src);
                self.emit_at(I::DebugCall {dst,args:one},site,0)?;
            }
        } else {
            self.emit(I::VarDump { args })?;
        }
        for &slot in &captured[..count] {
            self.emit(I::Clear { slot })?;
        }
        self.constant(Value::Null)
    }
    fn static_call(&mut self, name: &'a [u8], depth: usize, site: usize) -> Result<usize, CompileError> {
        self.depth(depth)?;
        let token = self.take();
        if self.php_diagnostics && self.linking && name.eq_ignore_ascii_case(b"Closure") && matches!(token.k,K::Name(n) if n.eq_ignore_ascii_case(b"bind")){
            self.expect(K::Lp)?;
            let src=self.expr(0,depth+1)?;
            let closure=self.slot()?;
            self.capture_argument(closure,src)?;
            self.expect(K::Comma)?;
            let args=self.positional_method_args(closure,2,depth)?;
            if args.len()<2{return Err(self.error("missing closure receiver"))}
            let dst=self.slot()?;
            self.emit_at(I::BindClosure{dst,closure,object:args[1],scope:args.get(2).copied(),invoke:false},site,args.len())?;
            for slot in args{self.emit(I::Clear{slot})?;}
            return Ok(dst)
        }
        let class = if self.linking && self.in_method && (name.eq_ignore_ascii_case(b"self")||name.eq_ignore_ascii_case(b"parent")||name.eq_ignore_ascii_case(b"static")){
            let scope=self.lexical_class.ok_or_else(||err(site,"class scope missing"))?;
            if name.eq_ignore_ascii_case(b"parent"){self.class_plans[scope].parent.ok_or_else(||err(site,"parent missing"))?}else{scope}
        }else{
            if let Some(owner)=self.class_plans.iter().position(|plan|plan.name.eq_ignore_ascii_case(name)){owner}
            else if self.linking && self.php_diagnostics && matches!(token.k,K::Name(_)) && self.cur().k!=K::Lp && !name.eq_ignore_ascii_case(b"self") && !name.eq_ignore_ascii_case(b"parent"){
                let message=ByteString::from_slices(&[br#"Class ""#,name,br#"" not found"#],self.limits.string_bytes,self.limits.string_bytes).map_err(|_|err(site,"class name capacity"))?;
                self.emit_at(I::StaticConstructorFault{message:Some(message)},site,0)?;
                return self.constant(Value::Null)
            }else{return Err(err(site,"unknown explicit static class"))}
        };
        let member = match token.k {
            K::Name(member) => member,
            K::Var(variable) => {
                let src = self.variable(variable)?;
                return self.dynamic_static_call(class, src, token.pos, depth);
            },
            K::Lb if self.linking && matches!(self.cur().k,K::Str(_,_))=>{
                let key=self.expr(0,depth+1)?;
                self.expect(K::Rb)?;
                return self.dynamic_static_call(class,key,token.pos,depth);
            },
            K::Lb if matches!(self.cur().k, K::Var(_)) => {
                let start = self.cur().pos;
                let src = self.expr(0, depth + 1)?;
                self.expect(K::Rb)?;
                return self.dynamic_static_call(class, src, start, depth);
            },
            K::Lb => return Err(err(token.pos, "braced method name needs a runtime variable expression")),
            _ => return Err(err(token.pos, "expected static method name")),
        };
        // self:: and parent:: retain the active object, but choose the
        // implementation from the explicitly named class. Late static binding
        // instead needs the ordinary virtual receiver lookup.
        let mut compatible = false;
        if self.php_diagnostics && self.linking && self.in_method {
            let mut cursor = self.lexical_class;
            while let Some(index) = cursor {
                if index == class { compatible = true; break; }
                cursor = self.class_plans[index].parent;
            }
        }
        if member.eq_ignore_ascii_case(execution::classes::CONSTRUCTOR_NAME) && !compatible {
            return self.static_constructor_fault(class, token.pos, depth);
        }
        let Some((owner, method)) = classes::resolve_method(&self.class_plans, class, member) else {
            if self.linking && self.in_method && classes::resolve_method(&self.class_plans,class,b"__call").is_some_and(|(_,m)|!m.is_static && m.params==2){
                let mut cursor=self.lexical_class;
                while let Some(index)=cursor{
                    if index==class{return self.missing_method(0,member,token.pos,depth);}
                    cursor=self.class_plans[index].parent;
                }
            }
            let (owner, handler) = classes::resolve_method(&self.class_plans, class, classes::CALL_STATIC)
                .ok_or_else(|| err(token.pos, "unknown static method"))?;
            if handler.is_abstract && self.php_diagnostics {
                return self.invalid_scoped_call(owner, member, true, token.pos, depth);
            }
            let function = self.symbol_in(handler.name, Some(owner))?;
            return self.call_static_fallback(function, member, token.pos, depth);
        };
        if self.linking && self.in_method && !method.is_static && method.visibility==execution::class_authority::Visibility::Private
            && self.lexical_class.is_some_and(|c|self.class_plans[c].parent==Some(class))
            && classes::resolve_method(&self.class_plans,class,b"__call").is_some(){
            return self.missing_method(0,member,token.pos,depth);
        }
        if compatible && !method.is_static && !method.is_abstract {
            if name.eq_ignore_ascii_case(b"static") {
                return self.method_call(0, member, depth);
            }
            let count = method.params;
            let names = method.names;
            let defaults = method.defaults;
            let refs = method.ref_mask;
            let function = self.symbol_in(method.name, Some(owner))?;
            self.expect(K::Lp)?;
            let bound = self.bind_arguments(&names[..count], refs >> 1, None, depth)?;
            let (args, supplied) = self.fill_defaults(&bound[..count], &defaults, Some(0))?;
            let mut clear = [0; MAX_ARGS];
            clear[..args.len()].copy_from_slice(&args);
            let end = args.len();
            let dst = self.slot()?;
            self.emit_at(I::MethodCall {dst, class, function, args}, token.pos, supplied)?;
            for &slot in &clear[1..end] { self.emit(I::Clear {slot})?; }
            return Ok(dst);
        }
        if !method.is_static || method.is_abstract {
            if self.php_diagnostics && self.linking && method.visibility == execution::class_authority::Visibility::Public {
                return self.invalid_scoped_call(owner, method.name, method.is_abstract, token.pos, depth);
            }
            return Err(err(token.pos, "static method must have a concrete body"));
        }
        let authority_check=method.visibility!=execution::class_authority::Visibility::Public;
        let count = method.params;
        let names = method.names;
        let defaults = method.defaults;
        let function = self.symbol_in(method.name, Some(owner))?;
        if authority_check { self.emit_at(I::StaticMethodAccess { function },token.pos,0)?; }
        self.expect(K::Lp)?;
        let bound = self.bind_arguments(&names[..count], 0, None, depth)?;
        let (args, supplied) = self.fill_defaults(&bound[..count], &defaults, None)?;
        let mut captured = [0; MAX_ARGS];
        captured[..count].copy_from_slice(&args);
        let dst = self.slot()?;
        // The class and member were resolved at compile time. A static
        // call has the same frame contract as an ordinary receiverless call.
        self.emit_at(I::Call { dst, function, args }, token.pos, supplied)?;
        self.sites.last_mut().ok_or_else(||err(site,"missing static call site"))?.called_class=Some(class as u8);
        for &slot in &captured[..count] { self.emit(I::Clear { slot })?; }
        Ok(dst)
    }
    fn invalid_scoped_call(
        &mut self, owner: usize, member: &[u8], abstract_method: bool, site: usize, depth: usize,
    ) -> Result<usize, CompileError> {
        let (prefix, suffix): (&[u8], &[u8]) = if abstract_method {
            (b"Cannot call abstract method ", b"()")
        } else {
            (b"Non-static method ", b"() cannot be called statically")
        };
        let message = ByteString::from_slices(
            &[prefix, self.class_plans[owner].name, b"::", member, suffix],
            self.limits.string_bytes, self.limits.string_bytes,
        ).map_err(|_| err(site, "method error message capacity"))?;
        self.scoped_fault(Some(message), site, depth)
    }

    fn static_constructor_fault(
        &mut self, class: usize, site: usize, depth: usize,
    ) -> Result<usize, CompileError> {
        if self.in_method {
            return Err(err(site, "scoped constructor call unsupported"));
        }
        let message = if let Some((owner, constructor)) =
            classes::resolve_method(&self.class_plans, class, execution::classes::CONSTRUCTOR_NAME)
        {
            let plan = &self.class_plans[owner];
            let parts: [&[u8]; 5] = [
                b"Non-static method ", plan.name, b"::", constructor.name, b"() cannot be called statically",
            ];
            let len = parts.iter().map(|part| part.len()).sum();
            let mut bytes = Vec::new();
            crate::memory::reserve(&mut bytes, len, self.limits.string_bytes)
                .map_err(|_| err(site, "constructor error message capacity"))?;
            for part in parts {
                bytes.extend_from_slice(part);
            }
            Some(ByteString::from_bytes(&bytes, self.limits.string_bytes)
                .map_err(|_| err(site, "constructor error message capacity"))?)
        } else {
            None
        };
        self.scoped_fault(message, site, depth)
    }
    fn scoped_fault(&mut self, message: Option<ByteString>, site: usize, depth: usize) -> Result<usize, CompileError> {
        self.expect(K::Lp)?;
        self.emit_at(I::StaticConstructorFault { message }, site, 0)?;
        // Parse each operand, but a failed resolution throws before evaluation.
        if self.cur().k != K::Rp {
            let arguments = self.slot()?;
            self.emit(I::ArrayNew { dst: arguments })?;
            self.bind_arguments(&[], 0, Some(arguments), depth)?;
        } else {
            self.expect(K::Rp)?;
        }
        self.constant(Value::Null)
    }

    fn call_static_fallback(
        &mut self, function: usize, member: &[u8], site: usize, depth: usize,
    ) -> Result<usize, CompileError> {
        self.expect(K::Lp)?;
        let array = self.slot()?;
        self.emit(I::ArrayNew { dst: array })?;
        self.bind_arguments(&[], 0, Some(array), depth)?;
        let method = ByteString::from_bytes(member, self.limits.string_bytes)
            .map_err(|_| err(site, "static method name capacity"))?;
        let name = self.constant(Value::Bytes(method))?;
        let mut args = Vec::new();
        crate::memory::reserve(&mut args, 2, MAX_ARGS)
            .map_err(|_| err(site, "static fallback argument capacity"))?;
        args.extend([name, array]);
        let dst = self.slot()?;
        self.emit_at(I::Call { dst, function, args }, site, 2)?;
        for slot in [name, array] {
            self.emit(I::Clear { slot })?;
        }
        Ok(dst)
    }

    // A single bounded lowering for string callbacks and variable-function calls.
    // Snapshot the callable before evaluating arguments; source-defined functions
    // are resolved at the VM call boundary, not speculatively during parsing.
    fn dynamic_function_call(&mut self, callable: usize, depth: usize, site: usize) -> Result<usize, CompileError> {
        self.depth(depth)?;
        let captured = self.slot()?;
        self.emit(I::Copy { dst: captured, src: callable })?;
        self.expect(K::Lp)?;
        let mut args = Vec::new();
        if !self.eat(K::Rp) {
            loop {
                if args.len() == MAX_ARGS { return Err(self.error("dynamic call argument limit")); }
                if matches!(self.cur().k, K::Name(_)) && self.ts.get(self.at+1).is_some_and(|t|t.k==K::Colon) {
                    return Err(self.error("dynamic named arguments not yet verified"));
                }
                let source = self.expr(0,depth+1)?;
                let slot = self.slot()?;
                self.emit(I::Copy { dst: slot, src: source })?;
                crate::memory::reserve(&mut args,1,MAX_ARGS)
                    .map_err(|_|self.error("dynamic call arguments capacity"))?;
                args.push(slot);
                if self.eat(K::Rp) { break; }
                self.expect(K::Comma)?;
                if self.eat(K::Rp) { break; }
            }
        }
        let result = self.slot()?;
        let supplied = args.len();
        let mut cleanup = [0usize; MAX_ARGS];
        cleanup[..supplied].copy_from_slice(&args);
        self.emit_at(I::DynamicCall { dst: result, callable: captured, args }, site, supplied)?;
        self.sites.last_mut().ok_or_else(||err(site,"missing dynamic call site"))?.direct=true;
        for slot in cleanup[..supplied].iter().copied() { self.emit(I::Clear {slot})?; }
        self.emit(I::Clear {slot: captured})?;
        Ok(result)
    }

    fn callback_tail(&mut self, callback: usize, depth: usize, site: usize) -> Result<usize, CompileError> {
        self.depth(depth)?;
        let captured = self.slot()?;
        self.emit(I::Copy { dst: captured, src: callback })?;
        let mut args = Vec::new();
        if !self.eat(K::Rp) {
            self.expect(K::Comma)?;
            if !self.eat(K::Rp) {
                loop {
                    if args.len() == MAX_ARGS { return Err(self.error("callback argument limit")); }
                    if matches!(self.cur().k, K::Name(_)) && self.ts.get(self.at+1).is_some_and(|t|t.k==K::Colon) {
                        return Err(self.error("callback named arguments not yet verified"));
                    }
                    let source = self.expr(0,depth+1)?;
                    let slot = self.slot()?;
                    self.emit(I::Copy { dst: slot, src: source })?;
                    crate::memory::reserve(&mut args,1,MAX_ARGS)
                        .map_err(|_|self.error("callback argument capacity"))?;
                    args.push(slot);
                    if self.eat(K::Rp) { break; }
                    self.expect(K::Comma)?;
                    if self.eat(K::Rp) { break; }
                }
            }
        }
        let dst = self.slot()?;
        let supplied = args.len();
        let mut cleanup = [0usize; MAX_ARGS];
        cleanup[..supplied].copy_from_slice(&args);
        self.emit_at(I::DynamicCall { dst, callable: captured, args },site,supplied)?;
        for slot in cleanup[..supplied].iter().copied() { self.emit(I::Clear {slot})?; }
        self.emit(I::Clear {slot: captured})?;
        Ok(dst)
    }

    fn call(&mut self,name:&'a [u8],d:usize,site:usize)->Result<usize,CompileError>{
        self.depth(d)?;
        if name.eq_ignore_ascii_case(b"is_a") || name.eq_ignore_ascii_case(b"is_subclass_of"){
            let strict=name.eq_ignore_ascii_case(b"is_subclass_of");
            self.expect(K::Lp)?;
            let src=self.slot()?;
            let value=self.expr(0,d+1)?;
            self.emit(I::Copy{dst:src,src:value})?;
            self.expect(K::Comma)?;
            let rhs=self.expr(0,d+1)?;
            let allow_string=if self.eat(K::Comma){match self.take().k{K::True=>true,K::False=>false,_=>return Err(self.error("expected boolean allow_string"))}}else{strict};
            self.expect(K::Rp)?;
            let dst=self.slot()?;
            self.emit_at(I::Relation{dst,src,rhs,strict,allow_string,dynamic:false},site,2)?;
            self.emit(I::Clear{slot:src})?;
            return Ok(dst);
        }
        if self.php_diagnostics && name.eq_ignore_ascii_case(b"get_parent_class") {
            self.expect(K::Lp)?;
            let [src, ..]=self.bind_arguments(&[Some(b"object_or_class")],0,None,d)?;
            let handled=src.is_none()&&self.handlers.is_some();
            if handled {
                let msg=ByteString::from_bytes(b"Calling get_parent_class() without arguments is deprecated",self.limits.string_bytes)
                    .map_err(|_|self.error("diagnostic message capacity"))?;
                let msg=self.constant(Value::Bytes(msg))?;
                self.diagnostic_event(execution::DiagnosticEvent::BuiltinDeprecation,msg,None,site)?;
            }
            let dst=self.slot()?;
            self.emit_at(I::ParentClass{dst,src,handled},site,usize::from(src.is_some()))?;
            if let Some(slot)=src{self.emit(I::Clear{slot})?;}
            return Ok(dst);
        }
        if name.eq_ignore_ascii_case(b"get_called_class") {
            self.expect(K::Lp)?;self.expect(K::Rp)?;
            let dst=self.slot()?;
            self.emit_at(I::CalledClass{dst},site,0)?;
            return Ok(dst);
        }
        let count=name.eq_ignore_ascii_case(b"func_num_args");
        let single=name.eq_ignore_ascii_case(b"func_get_arg");
        if count || single || name.eq_ignore_ascii_case(b"func_get_args") {
            self.expect(K::Lp)?;
            let index=if single {Some(self.expr(0,d+1)?)}else{None};
            self.expect(K::Rp)?;
            let dst=self.slot()?;
            self.emit_at(I::FrameArgs{dst,index,count},site,0)?;
            return Ok(dst);
        }
        if self.request.is_some() {
            if let Some(dst)=self.request_builtin(name,d,site)? {return Ok(dst)}
        }
        if self.handlers.is_some() {
            if let Some(dst)=self.handler_builtin(name,d,site)? {return Ok(dst)}
        }
        if self.linking && (name.eq_ignore_ascii_case(b"exit")||name.eq_ignore_ascii_case(b"die")){
            self.expect(K::Lp)?;
            let args=self.bind_arguments(&[Some(b"status".as_slice())],0,None,d)?;
            let src=match args[0]{Some(s)=>s,None=>self.constant(Value::Int(0))?};
            self.emit_at(I::Terminate{src},site,usize::from(args[0].is_some()))?;
            return self.constant(Value::Null)
        }
        if name.eq_ignore_ascii_case(b"dirname") && self.ts.get(self.at+1).is_some_and(|t|matches!(t.k,K::Name(v) if v.eq_ignore_ascii_case(b"__FILE__")))
            && self.ts.get(self.at+2).is_some_and(|t|t.k==K::Rp){
            self.expect(K::Lp)?;self.take();self.expect(K::Rp)?;
            let path=self.source_constant(SourceConstant::Directory,site)?;
            return self.constant(path)
        }
        if (name.eq_ignore_ascii_case(b"get_required_files")||name.eq_ignore_ascii_case(b"get_included_files"))&&!self.in_method {
            // Single-unit case. File linking lowers the multi-file registry at each top-level call.
            self.expect(K::Lp)?;self.expect(K::Rp)?;
            let file=self.source_constant(SourceConstant::File,site)?;
            let src=self.constant(file)?;
            let dst=self.slot()?;
            self.emit(I::ArrayNew{dst})?;
            self.emit(I::ArraySet{array:dst,key:None,src})?;
            return Ok(dst)
        }
        if name.eq_ignore_ascii_case(b"debug_print_backtrace") || name.eq_ignore_ascii_case(b"debug_backtrace"){
            self.expect(K::Lp)?;
            let args=self.bind_arguments(&[Some(b"options".as_slice()),Some(b"limit".as_slice())],0,None,d)?;
            let dst=self.slot()?;
            self.emit_at(I::PrintTrace{table:name.eq_ignore_ascii_case(b"debug_backtrace"),dst,options:args[0],limit:args[1]},site,args.iter().flatten().count())?;
            return Ok(dst)
        }
        if name.eq_ignore_ascii_case(b"ini_set") && self.ts.get(self.at+1).is_some_and(|t|matches!(t.k,K::Str(b"zend.enable_gc",_))){
            self.expect(K::Lp)?;
            self.take();
            self.expect(K::Comma)?;
            let enable=match self.take().k {
                K::Str(b"0",_)|K::Num(b"0")=>Some(false),
                K::Str(b"1",_)|K::Num(b"1")=>Some(true),
                _=>return Err(self.error("unsupported GC setting"))
            };
            self.expect(K::Rp)?;
            let dst=self.slot()?;
            self.emit_at(I::GcControl{dst,enable,ini:true},site,2)?;
            return Ok(dst)
        }
        let ini=name.eq_ignore_ascii_case(b"ini_get") && self.ts.get(self.at+1).is_some_and(|t|matches!(t.k,K::Str(b"zend.enable_gc",_)));
        if ini || [b"gc_enable".as_slice(),b"gc_disable",b"gc_enabled"].iter().any(|n|name.eq_ignore_ascii_case(n)){
            self.expect(K::Lp)?;
            if ini{self.take();}
            self.expect(K::Rp)?;
            let dst=self.slot()?;
            let enable=if ini || name.eq_ignore_ascii_case(b"gc_enabled"){None}else{Some(name.eq_ignore_ascii_case(b"gc_enable"))};
            self.emit_at(I::GcControl{dst,enable,ini},site,usize::from(ini))?;
            return Ok(dst)
        }
        if name.eq_ignore_ascii_case(b"min") || name.eq_ignore_ascii_case(b"max") {
            self.expect(K::Lp)?;
            let values = self.slot()?;
            self.emit(I::ArrayNew { dst: values })?;
            let mut supplied = 0;
            while !self.eat(K::Rp) {
                // Keep one bounded argument table rather than requiring a
                // function frame with one slot per variadic parameter.
                let value = self.expr(0, d + 1)?;
                self.emit(I::ArraySet { array: values, key: None, src: value })?;
                if !self.vars.iter().any(|&(_, slot)| slot == value) {
                    self.emit(I::Clear { slot: value })?;
                }
                supplied += 1;
                if !self.eat(K::Comma) {
                    self.expect(K::Rp)?;
                    break;
                }
            }
            let dst = self.slot()?;
            let op = if name.eq_ignore_ascii_case(b"min") {
                execution::Sequence::Minimum
            } else {
                execution::Sequence::Maximum
            };
            let mut args = Vec::new();
            crate::memory::reserve(&mut args, 1, MAX_ARGS).map_err(|_| self.error("argument capacity"))?;
            args.push(values);
            self.emit_at(I::Sequence { dst, op, args }, site, supplied)?;
            self.emit(I::Clear { slot: values })?;
            return Ok(dst);
        }
        if let Some(op)=execution::Sequence::named(name).filter(|op| !op.moves_cursor() ||
            self.ts.get(self.at+1).is_some_and(|t| matches!(t.k,K::Var(_))) &&
            self.ts.get(self.at+2).is_some_and(|t| matches!(t.k,K::Rp|K::Ls|K::Comma))) {
            self.expect(K::Lp)?;
            let mut args=Vec::new();
            if op.mutates(){
                let root=self.named_slot()?;
                if op.moves_cursor(){
                    crate::memory::reserve(&mut args,2,MAX_ARGS).map_err(|_|self.error("argument capacity"))?;
                    args.push(root);
                    if self.eat(K::Ls){
                        let key=self.expr(0,d+1)?;
                        self.expect(K::Rs)?;
                        let saved=self.slot()?;
                        self.emit(I::Copy{dst:saved,src:key})?;
                        args.push(saved);
                    }
                    self.eat(K::Comma);
                    self.expect(K::Rp)?;
                }else if self.eat(K::Comma){args=self.positional_method_args(root,MAX_ARGS-1,d)?;}
                else{self.expect(K::Rp)?;crate::memory::reserve(&mut args,1,MAX_ARGS).map_err(|_|self.error("argument capacity"))?;args.push(root);}
            }else{
                let names=op.parameter_names();
                let bound=self.bind_arguments(names.unwrap_or(&[None;MAX_ARGS]),0,None,d)?;
                if let Some(names)=names {
                    let required=op.required_parameters();
                    if names.len()<required || bound[..required].iter().any(Option::is_none){
                        return Err(self.error("missing required argument"));
                    }
                }
                crate::memory::reserve(&mut args,MAX_ARGS,MAX_ARGS).map_err(|_|self.error("argument capacity"))?;
                args.extend(bound.into_iter().flatten());
            }
            let argc=args.len();
            if !op.accepts(argc){return Err(self.error("unsupported argument count"));}
            let dst=self.slot()?;
            let mut cleanup=[0;MAX_ARGS];
            cleanup[..argc].copy_from_slice(&args);
            self.emit_at(I::Sequence{dst,op,args},site,argc)?;
            for &slot in &cleanup[usize::from(op.mutates())..argc]{self.emit(I::Clear{slot})?;}
            return Ok(dst)
        }
        if name.eq_ignore_ascii_case(b"array_push"){
            self.expect(K::Lp)?;
            let array=self.named_slot()?;
            let args=if self.eat(K::Comma){self.positional_method_args(array,MAX_ARGS-1,d)?}
                else{self.expect(K::Rp)?;Vec::new()};
            let dst=self.slot()?;
            self.emit_at(I::ArrayCount{dst,array},site,args.len())?;
            for &src in args.iter().skip(1){
                self.emit_at(I::ArraySet{array,key:None,src},site,args.len())?;
                self.emit(I::Clear{slot:src})?;
            }
            if args.len()>1{self.emit(I::ArrayCount{dst,array})?;}
            return Ok(dst)
        }
        if name.eq_ignore_ascii_case(b"get_object_vars") {
            self.expect(K::Lp)?;
            let src=self.expr(0,d+1)?;
            self.eat(K::Comma);
            self.expect(K::Rp)?;
            let dst=self.slot()?;
            self.emit_at(I::ObjectVars{dst,src},site,1)?;
            return Ok(dst);
        }
        if name.eq_ignore_ascii_case(b"call_user_func_array") {
            // Preserve evaluation order and capture the callable before evaluating
            // the argument table. Named top-level arguments may only name the
            // respective native parameters, not forwarded user parameters.
            self.expect(K::Lp)?;
            if let K::Name(label) = self.cur().k {
                if self.ts.get(self.at + 1).is_some_and(|token| token.k == K::Colon) {
                    if label != b"callback" { return Err(self.error("unknown callback argument label")); }
                    self.take(); self.expect(K::Colon)?;
                }
            }
            let callback = self.expr(0, d + 1)?;
            let captured = self.slot()?;
            self.emit(I::Copy { dst: captured, src: callback })?;
            self.expect(K::Comma)?;
            if let K::Name(label) = self.cur().k {
                if self.ts.get(self.at + 1).is_some_and(|token| token.k == K::Colon) {
                    if label != b"args" { return Err(self.error("unknown args argument label")); }
                    self.take(); self.expect(K::Colon)?;
                }
            }
            let values = self.expr(0, d + 1)?;
            let captured_values = self.slot()?;
            self.emit(I::Copy { dst: captured_values, src: values })?;
            self.eat(K::Comma);
            self.expect(K::Rp)?;
            let dst = self.slot()?;
            self.emit_at(I::DynamicArrayCall { dst, callable: captured, arguments: captured_values }, site, 2)?;
            self.emit(I::Clear { slot: captured })?;
            self.emit(I::Clear { slot: captured_values })?;
            return Ok(dst);
        }
        if name.eq_ignore_ascii_case(b"call_user_func") {
            self.expect(K::Lp)?;
            if self.eat(K::Rp) { return Err(self.error("callback argument required")); }
            let mut named = false;
            if let K::Name(label) = self.cur().k {
                if self.ts.get(self.at+1).is_some_and(|t|t.k==K::Colon) {
                    if label != b"callback" { return Err(self.error("unknown callback argument label")); }
                    self.take(); self.expect(K::Colon)?;
                    named = true;
                }
            }
            let callback = self.expr(0,d+1)?;
            if named && self.cur().k != K::Rp {
                // A positional argument after a named callback is invalid PHP.
                // Named forwarding remains a separate, unverified contract.
                return Err(self.error("positional argument after named argument"));
            }
            return self.callback_tail(callback,d,site);
        }
        self.expect(K::Lp)?;
        if [b"array_merge".as_slice(),b"array_keys",b"array_values",b"array_map"].iter().any(|n|name.eq_ignore_ascii_case(n)){
            return self.array_builtin(name,d,site)
        }
        if name.eq_ignore_ascii_case(b"printf") || name.eq_ignore_ascii_case(b"sprintf") {
            return self.formatted(name.eq_ignore_ascii_case(b"printf"),d);
        }
        if name.eq_ignore_ascii_case(b"error_reporting"){
            let bound=self.bind_arguments(&[Some(b"error_level".as_slice())],0,None,d)?;
            let src=match bound[0]{Some(slot)=>slot,None=>self.constant(Value::Null)?};
            let dst=self.slot()?;
            self.emit(I::ErrorReporting{dst,src})?;
            return Ok(dst)
        }
        if global_constants::builtin(name) { return self.global_constant_call(name, d, site); }
        if name.eq_ignore_ascii_case(b"var_dump") { return self.var_dump(d,site); }
        if name.eq_ignore_ascii_case(b"print_r") {
            let names = [Some(b"value".as_slice()), Some(b"return".as_slice())];
            let [value, return_flag, ..] = self.bind_arguments(&names, 0, None, d)?;
            let src = value.ok_or_else(|| self.error("missing required argument"))?;
            let dst = self.slot()?;
            self.emit_at(I::PrintR { dst, src, return_flag }, site, 1 + usize::from(return_flag.is_some()))?;
            for slot in [Some(src), return_flag].into_iter().flatten() { self.emit(I::Clear { slot })?; }
            return Ok(dst);
        }
        if name.eq_ignore_ascii_case(b"method_exists") {
            let names: &[Option<&[u8]>] = &[Some(b"object_or_class"), Some(b"method")];
            let bound = self.bind_arguments(names, 0, None, d)?;
            let receiver = bound[0].ok_or_else(|| self.error("missing required argument"))?;
            let member = bound[1].ok_or_else(|| self.error("missing required argument"))?;
            let input = self.slot()?;
            self.emit(I::ArrayNew { dst: input })?;
            self.emit(I::ArraySet { array: input, key: None, src: receiver })?;
            self.emit(I::ArraySet { array: input, key: None, src: member })?;
            let dst = self.slot()?;
            self.emit_at(I::TypeInspect { dst, src: input, op: execution::TypeOperation::MethodExists }, site, 2)?;
            self.emit(I::Clear { slot: input })?;
            for slot in [receiver, member] { self.emit(I::Clear { slot })?; }
            return Ok(dst);
        }
        if let Some(op) = execution::TypeOperation::named(name) {
            // Ordered static defaults and declaration scopes require the unit interpreter.
            if matches!(op, execution::TypeOperation::ClassVars) {
                self.class_defaults = true;
            }
            // Pair-shaped native predicates borrow two PHP-owned operands in
            // source evaluation order, including references and object edges.
            if matches!(op, execution::TypeOperation::ArrayKeyExists | execution::TypeOperation::PropertyExists
                | execution::TypeOperation::StrContains | execution::TypeOperation::StrStartsWith | execution::TypeOperation::StrEndsWith)
            {
                let names: &[Option<&[u8]>] = match op {
                    execution::TypeOperation::ArrayKeyExists => &[Some(b"key"), Some(b"array")],
                    execution::TypeOperation::PropertyExists => &[Some(b"object_or_class"), Some(b"property")],
                    _ => &[Some(b"haystack"), Some(b"needle")],
                };
                let bound = self.bind_arguments(names, 0, None, d)?;
                let first = bound[0].ok_or_else(|| self.error("missing required argument"))?;
                let second = bound[1].ok_or_else(|| self.error("missing required argument"))?;
                let input = self.slot()?;
                self.emit(I::ArrayNew { dst: input })?;
                self.emit(I::ArraySet { array: input, key: None, src: first })?;
                self.emit(I::ArraySet { array: input, key: None, src: second })?;
                let dst = self.slot()?;
                self.emit_at(I::TypeInspect { dst, src: input, op }, site, 2)?;
                self.emit(I::Clear { slot: input })?;
                self.emit(I::Clear { slot: first })?;
                self.emit(I::Clear { slot: second })?;
                return Ok(dst);
            }
            if matches!(op, execution::TypeOperation::ClassExists | execution::TypeOperation::InterfaceExists | execution::TypeOperation::FunctionExists) {
                let names: &[Option<&[u8]>] = if op == execution::TypeOperation::FunctionExists {
                    &[Some(b"function")]
                } else {
                    if op == execution::TypeOperation::InterfaceExists {
                        &[Some(b"interface"), Some(b"autoload")]
                    } else {
                        &[Some(b"class"), Some(b"autoload")]
                    }
                };
                let bound = self.bind_arguments(names, 0, None, d)?;
                let src = bound[0].ok_or_else(|| self.error("missing required argument"))?;
                let supplied = bound.iter().take(names.len()).filter(|value| value.is_some()).count();
                let dst = self.slot()?;
                self.emit_at(I::TypeInspect { dst, src, op }, site, supplied)?;
                // Evaluate optional autoload in the original argument order.
                // The VM currently has no registered autoload handlers.
                for slot in bound.iter().take(names.len()).flatten() {
                    self.emit(I::Clear { slot: *slot })?;
                }
                return Ok(dst);
            }
            // One argument, no later argument effects to snapshot. Borrow its
            // resolved value directly, avoiding an extra array/object owner.
            let native_parameter: &[u8] = match op {
                execution::TypeOperation::Chr => b"codepoint",
                execution::TypeOperation::Ord => b"character",
                execution::TypeOperation::IsNan | execution::TypeOperation::IsFinite
                    | execution::TypeOperation::IsInfinite => b"num",
                execution::TypeOperation::ArrayIsList => b"array",
                _ => b"value",
            };
            if let K::Name(parameter) = self.cur().k {
                if self.ts.get(self.at + 1).is_some_and(|token| token.k == K::Colon) {
                    if parameter != native_parameter { return Err(self.error("unknown named argument")); }
                    self.take();
                    self.expect(K::Colon)?;
                }
            }
            let src = self.expr(0, d + 1)?;
            self.eat(K::Comma);
            self.expect(K::Rp)?;
            let dst = self.slot()?;
            self.emit_at(I::TypeInspect { dst, src, op }, site, 1)?;
            if !self.vars.iter().any(|(_, slot)| *slot == src) {
                self.emit(I::Clear { slot: src })?;
            }
            return Ok(dst);
        }
        if name.eq_ignore_ascii_case(b"get_class") {
            if let Some(owner)=self.lexical_class.filter(|_|self.cur().k==K::Rp){
                self.expect(K::Rp)?;
                let dst=self.slot()?;
                self.emit_at(I::LexicalClass{dst,owner},site,0)?;
                return Ok(dst);
            }
            let names = [Some(b"object".as_slice())];
            let [src, ..] = self.bind_arguments(&names, 0, None, d)?;
            let src = src.ok_or_else(|| self.error("get_class requires an explicit object"))?;
            let dst = self.slot()?;
            self.emit_at(I::GetClass { dst, src }, site, 1)?;
            self.emit(I::Clear { slot: src })?;
            return Ok(dst);
        }
        if name.eq_ignore_ascii_case(b"bin2hex") {
            let names = [Some(b"string".as_slice())];
            let [src, ..] = self.bind_arguments(&names, 0, None, d)?;
            let src = src.ok_or_else(|| self.error("missing required argument"))?;
            let dst = self.slot()?;
            self.emit_at(I::Bin2Hex { dst, src }, site, 1)?;
            self.emit(I::Clear { slot: src })?;
            return Ok(dst);
        }
        if let Some((bounded, ignore_case)) = string_comparison_options(name) {
            let names = [Some(b"string1".as_slice()), Some(b"string2".as_slice()), Some(b"length".as_slice())];
            let count = if bounded { 3 } else { 2 };
            let [left, right, length, ..] = self.bind_arguments(&names[..count], 0, None, d)?;
            let left = left.ok_or_else(|| self.error("missing required argument"))?;
            let right = right.ok_or_else(|| self.error("missing required argument"))?;
            if bounded && length.is_none() { return Err(self.error("missing required argument")); }
            let dst = self.slot()?;
            self.emit_at(I::StringCompare { dst, left, right, length, ignore_case }, site, count)?;
            for slot in [Some(left), Some(right), length].into_iter().flatten() {
                self.emit(I::Clear { slot })?;
            }
            return Ok(dst);
        }
        if name.eq_ignore_ascii_case(b"strlen") {
            if let K::Name(parameter) = self.cur().k {
                if self.ts.get(self.at + 1).is_some_and(|token| token.k == K::Colon) {
                    if parameter != b"string" { return Err(self.error("unknown strlen argument")); }
                    self.take();
                    self.expect(K::Colon)?;
                }
            }
            let src = self.expr(0, d + 1)?;
            self.eat(K::Comma);
            self.expect(K::Rp)?;
            let dst = self.slot()?;
            let src=if self.handlers.is_some()&&!self.in_method {
                self.diagnostic_event(execution::DiagnosticEvent::Length,src,None,site)?
            }else{src};
            self.emit_at(I::StringLength { dst, src },site,1)?;
            return Ok(dst);
        }
        if name.eq_ignore_ascii_case(b"range") {
            let names = [Some(b"start".as_slice()), Some(b"end".as_slice()), Some(b"step".as_slice())];
            let [start, end, step, ..] = self.bind_arguments(&names, 0, None, d)?;
            let start = start.ok_or_else(|| self.error("missing required argument"))?;
            let end = end.ok_or_else(|| self.error("missing required argument"))?;
            let dst = self.slot()?;
            self.emit_at(I::IntegerRange { dst, start, end, step }, site, if step.is_some() { 3 } else { 2 })?;
            for slot in [Some(start), Some(end), step].into_iter().flatten() {
                self.emit(I::Clear { slot })?;
            }
            return Ok(dst);
        }
        if name.eq_ignore_ascii_case(b"str_repeat") {
            let names = [Some(b"string".as_slice()), Some(b"times".as_slice())];
            let [src, times, ..] = self.bind_arguments(&names, 0, None, d)?;
            let src = src.ok_or_else(|| self.error("missing required argument"))?;
            let times = times.ok_or_else(|| self.error("missing required argument"))?;
            let dst = self.slot()?;
            self.emit_at(I::StringRepeat { dst, src, times }, site, 2)?;
            self.emit(I::Clear { slot: src })?;
            self.emit(I::Clear { slot: times })?;
            return Ok(dst);
        }
        let intdiv = name.eq_ignore_ascii_case(b"intdiv");
        let (mask, defaults, names, count, variadic) = if intdiv {
            let mut names = [None; MAX_ARGS];
            names[0] = Some(b"num1".as_slice());
            names[1] = Some(b"num2".as_slice());
            (0, [None; MAX_ARGS], names, 2, false)
        } else {
            self.signatures.iter().find(|signature| signature.name.eq_ignore_ascii_case(name))
                .map(|s| (s.mask, s.defaults, s.names, s.count, s.variadic))
                .ok_or_else(|| self.error("unknown function"))?
        };
        // Parse and snapshot in source order, independently of parameter order.
        let fixed=if variadic {count-1}else{count};
        let rest=if variadic {let dst=self.slot()?;self.emit(I::ArrayNew{dst})?;Some(dst)}else{None};
        let bound = self.bind_arguments(&names[..fixed], mask, rest, d)?;
        if intdiv {
            let left = bound[0].ok_or_else(|| self.error("missing required argument"))?;
            let right = bound[1].ok_or_else(|| self.error("missing required argument"))?;
            let dst = self.slot()?;
            self.emit_at(I::IntDiv { dst, left, right }, site, 2)?;
            self.emit(I::Clear { slot: left })?;
            self.emit(I::Clear { slot: right })?;
            return Ok(dst);
        }
        // Let the runtime bind an incomplete positional call so that a
        // surrounding catch sees the same error as a dynamic invocation.
        let passed=bound[..fixed].iter().take_while(|a|a.is_some()).count();
        if self.php_diagnostics && mask==0 && !variadic && passed<fixed &&
           defaults[passed].is_none() && bound[passed..fixed].iter().all(Option::is_none) {
            let callable=self.constant(Value::Bytes(self.class_identifier(name,false)?))?;
            let mut args=Vec::new();
            crate::memory::reserve(&mut args,passed,MAX_ARGS).map_err(|_|self.error("argument capacity"))?;
            args.extend(bound[..passed].iter().flatten().copied());
            let dst=self.slot()?;
            self.emit_at(I::DynamicCall{dst,callable,args},site,passed)?;
            return Ok(dst);
        }
        // Fill only missing parameters, then pass slots in declaration order.
        let (mut args, supplied) = self.fill_defaults(&bound[..fixed], &defaults, None)?;
        if let Some(rest)=rest{
            crate::memory::reserve(&mut args,1,MAX_ARGS).map_err(|_| self.error("argument capacity"))?;
            args.push(rest);
        }
        let function=self.symbol(name)?; let dst=self.slot()?;
        let mut clear=Vec::new(); clear.try_reserve_exact(args.len()).map_err(|_|self.error("argument cleanup reservation"))?;
        clear.extend_from_slice(&args);
        self.emit_at(I::Call{dst,function,args}, site, supplied)?;
        for slot in clear {self.emit(I::Clear{slot})?;} Ok(dst)
    }
    fn fill_defaults(
        &mut self, bound: &[Option<usize>], defaults: &[Option<usize>; MAX_ARGS], receiver: Option<usize>,
    ) -> Result<(Vec<usize>, usize), CompileError> {
        let supplied = bound.iter().rposition(Option::is_some).map_or(0, |index| index + 1);
        let mut args = Vec::new();
        crate::memory::reserve(&mut args, bound.len() + usize::from(receiver.is_some()), MAX_ARGS)
            .map_err(|_| self.error("argument capacity"))?;
        args.extend(receiver);
        for (index, argument) in bound.iter().enumerate() {
            let slot = if let Some(slot) = argument {
                *slot
            } else {
                let token = defaults[index].ok_or_else(|| self.error("missing required argument"))?;
                let value = self.declared_default(token)?;
                self.constant(value)?
            };
            args.push(slot);
        }
        Ok((args, supplied))
    }
    // A constructor-free allocation has a unique compiler-owned temporary.
    // Once the argument slot owns it there is no additional receiver root.
    fn capture_argument(&mut self,dst:usize,src:usize)->Result<(),CompileError>{
        let fresh=matches!(self.code.last(),Some(I::ClassNew{dst,..}|I::CloneObject{dst,..}) if *dst==src) || matches!(self.code.get(self.code.len().saturating_sub(2)),Some(I::CloneCall{args,..}) if args.first()==Some(&src));
        self.emit(I::Copy{dst,src})?;
        if fresh {self.emit(I::Clear{slot:src})?;}
        Ok(())
    }
    fn bind_arguments(
        &mut self, names: &[Option<&[u8]>], mask: u32, rest: Option<usize>, d: usize,
    ) -> Result<[Option<usize>; MAX_ARGS], CompileError> {
        let fixed = names.len();
        let mut extra_names=[None;MAX_ARGS];let mut supplied=0;let mut unpacked=false;
        let mut bound=[None;MAX_ARGS]; let mut positional=0; let mut named=false;
        if !self.eat(K::Rp){loop{
            let label=match self.cur().k {
                K::Name(n) if self.ts.get(self.at+1).is_some_and(|t|t.k==K::Colon)=>Some(n),
                // PHP allows this keyword as a named argument label (print_r).
                K::Return if self.ts.get(self.at+1).is_some_and(|t|t.k==K::Colon)
                    && names.contains(&Some(b"return".as_slice())) => Some(b"return".as_slice()),
                _=>None,
            };
            if supplied>=MAX_ARGS{return Err(self.error("unsupported argument count"));}
            supplied+=1;
            let index=if let Some(label)=label {
                self.take();self.expect(K::Colon)?;named=true;
                match names.iter().position(|n|*n==Some(label)) {
                    Some(i)=>i,None if rest.is_some()=>fixed,None=>return Err(self.error("unknown named argument")),
                }
            }else{
                if named{return Err(self.error("positional argument after named argument"));}
                let index=positional;positional+=1;index
            };
            if index>=fixed {
                let array=rest.ok_or_else(||self.error("unsupported argument count"))?;
                // The PHP frontend can raise catchable duplicate-name and ordering errors.
                if self.php_diagnostics && fixed==0 && label.is_none() && self.eat(K::Ellipsis){
                    unpacked=true;
                    let site=self.cur().pos;
                    let src=self.expr(0,d+1)?;
                    self.collect_array(array,src,link::Collect::Spread,site)?;
                    if self.eat(K::Rp){break;}self.expect(K::Comma)?;if self.eat(K::Rp){break;}continue;
                }
                if unpacked && label.is_none(){return Err(self.error("positional argument after unpacking"));}
                let key=if let Some(label)=label {
                    if extra_names.contains(&Some(label)){return Err(self.error("duplicate variadic named argument"));}
                    extra_names[supplied-1]=Some(label);
                    let bytes=ByteString::from_bytes(label,self.limits.string_bytes).map_err(|_|self.error("argument name capacity"))?;
                    Some(self.constant(Value::Bytes(bytes))?)
                }else{None};
                let src=self.expr(0,d+1)?;
                if unpacked{if let Some(key)=key{self.emit(I::SpreadCheck{array,key})?;}}
                self.emit(I::ArraySet{array,key,src})?;
                if self.eat(K::Rp){break;}self.expect(K::Comma)?;if self.eat(K::Rp){break;}continue;
            }
            if bound[index].is_some(){return Err(self.error("duplicate argument"));}
            let by_ref=mask & (1u32 << index) != 0;
            let temp=self.slot()?;
            if by_ref {
                self.reference_source(temp,d+1)?;
                if !matches!(self.cur().k,K::Comma|K::Rp){return Err(self.error("reference argument must be a simple variable, property or element"));}
            } else {let arg=self.expr(0,d+1)?;self.capture_argument(temp,arg)?;}
            bound[index]=Some(temp);
            if self.eat(K::Rp){break;} self.expect(K::Comma)?; if self.eat(K::Rp){break;}
        }}
        Ok(bound)
    }


    // A closure has its own formals, including an optional final rest register,
    // but uses the existing entry and
    // return contracts. Its lexical type scope is not method access authority.
    fn closure_parameters(&mut self, site: usize) -> Result<(usize, Vec<Value>, bool), CompileError> {
        self.expect(K::Lp)?;
        let mut params = 0usize;
        let mut defaults = Vec::new();
        let mut variadic = false;
        if !self.eat(K::Rp) {
            loop {
                let typed = if let Some(end) = parameters::scan_prefix(&self.ts, self.at) {
                    let (contract, _) = return_types::parse_parameter(self, site)?;
                    if self.at != end { return Err(self.error("Closure parameter type signature mismatch")); }
                    Some(contract)
                } else { None };
                if params >= MAX_ARGS || self.cur().k == K::Amp {
                    return Err(self.error("Closure parameter form not yet supported"));
                }
                let rest = self.eat(K::Ellipsis);
                let token = self.take();
                let K::Var(name) = token.k else { return Err(err(token.pos, "expected Closure parameter")); };
                if name == b"this" {
                    return Err(self.declaration_error(token.pos, false, &[b"Cannot use $this as parameter"]));
                }
                if self.vars.iter().any(|(prior, _)| *prior == name) {
                    return Err(self.declaration_error(token.pos, false, &[b"Redefinition of parameter $", name]));
                }
                let slot = self.variable(name)?;
                params += 1;
                if self.eat(K::Assign) {
                    if rest { return Err(self.error("variadic parameter cannot have a default")); }
                    let value = self.default_value()?;
                    if let Some(contract) = &typed {
                        parameters::validate_default(self, contract, &value, name, site, token.pos)?;
                    }
                    self.retain_parameter_default(&mut defaults, value)?;
                } else if !rest && !defaults.is_empty() {
                    return Err(self.error("required parameter after optional unsupported"));
                }
                if let Some(contract) = typed {
                    let label = ByteString::from_bytes(name, self.limits.string_bytes)
                        .map_err(|_| err(token.pos, "parameter name capacity"))?;
                    if let Some(contract) = parameters::scalar(&contract) {
                        self.emit_at(I::VerifyParameter { slot, name: label, contract, variadic: rest, by_ref: false }, site, 0)?;
                    } else {
                        self.class_metadata(parameters::metadata_cost(&contract, 0, token.pos)?)?;
                        self.emit_at(I::VerifyGeneralParameter { slot, name: label,
                            contract: execution::GeneralParameterType { contract }, variadic: rest }, site, 0)?;
                    }
                }
                if rest {
                    variadic = true;
                    self.eat(K::Comma);
                    self.expect(K::Rp)?;
                    break;
                }
                if self.eat(K::Rp) { break; }
                self.expect(K::Comma)?;
                if self.eat(K::Rp) { break; }
            }
        }
        Ok((params, defaults, variadic))
    }

    fn closure_return_contract(&mut self) -> Result<(), CompileError> {
        if self.eat(K::Colon) {
            let pos = self.cur().pos;
            let contract = return_types::parse(self)?;
            self.class_metadata(parameters::metadata_cost(&contract, 0, pos)?)?;
            self.return_type = Some(contract);
        }
        Ok(())
    }

    fn closure_identity(&mut self, site: usize, bound_this: bool) -> Result<ClosureIdentity, CompileError> {
        let line = self.line(site);
        crate::memory::reserve(&mut self.closure_lines, 1, DEPTH)
            .map_err(|_| err(site, "Closure diagnostic nesting capacity"))?;
        self.closure_lines.push(line);
        let root = if let Some((owner, name)) = self.named_callable {
            let (class, separator): (&[u8], &[u8]) = owner.map_or((b"".as_slice(), b"".as_slice()), |index| (self.class_plans[index].name, b"::".as_slice()));
            Some(ByteString::from_slices(&[class, separator, name, b"()"], SOURCE_LIMIT, self.limits.string_bytes)
                .map_err(|_| err(site, "Closure diagnostic name capacity"))?)
        } else { None };
        let cost = std::mem::size_of::<ClosureIdentity>()
            .checked_add(self.closure_lines.len() * std::mem::size_of::<u32>())
            .and_then(|n| n.checked_add(root.as_ref().map_or(0, ByteString::len)))
            .ok_or_else(|| err(site, "Closure diagnostic metadata limit"))?;
        self.class_metadata(cost)?;
        let mut lines = Vec::new();
        crate::memory::reserve(&mut lines, self.closure_lines.len(), DEPTH)
            .map_err(|_| err(site, "Closure diagnostic lines capacity"))?;
        lines.extend_from_slice(&self.closure_lines);
        Ok(ClosureIdentity { root, lines, lexical_class: self.closure_type_scope, bound_this, is_static:false,receiver:None,uses_this:false })
    }

    /// Anonymous function expressions have a distinct frame, lexical variables
    /// and a bounded by-value environment. No reference forwarding is inferred.
    fn anonymous_function(&mut self, depth: usize, site: usize, static_binding: bool) -> Result<usize, CompileError> {
        self.depth(depth)?;
        // Capture the original immutable object identity, never an alias to a
        // stack frame. A static Closure cannot inherit `$this`.
        let enclosing_method = self.in_method;
        let enclosing_method_body = self.method_body;
        let enclosing_class = self.lexical_class;
        let enclosing_this = self.closure_this;
        let outer_optional=std::mem::take(&mut self.optional_receiver);
        let outer_type_scope = self.closure_type_scope;
        self.closure_type_scope = enclosing_class.or(outer_type_scope);
        let bind_this = !static_binding && (enclosing_method || enclosing_this);
        if self.cur().k == K::Amp {
            return Err(self.error("reference return Closure not yet supported"));
        }
        // An explicit-use Closure is an independent lexical frame. Suspend
        // any enclosing arrow scope so its parameters are not misclassified
        // as implicit captures while compiling this function's formals.
        let mut parent_arrow = self.arrow_capture.take();
        let mut outer_vars = std::mem::take(&mut self.vars);
        self.in_method = false;
        self.method_body = false;
        self.lexical_class = self.closure_type_scope;
        self.closure_this = bind_this;
        let outer_code = std::mem::take(&mut self.code);
        let mut outer_slots = std::mem::take(&mut self.slots);
        let outer_sites = std::mem::take(&mut self.sites);
        let outer_return = self.return_type.take();
        let mut identity = self.closure_identity(site, bind_this)?;
        identity.is_static=static_binding;
        // A Closure cannot inherit loop or exception lexical regions from its
        // creator. Its frame is a new independent control-flow boundary.
        let outer_loops = std::mem::take(&mut self.loops);
        let outer_protected = std::mem::replace(&mut self.protected_depth, 0);
        let outer_finally = std::mem::replace(&mut self.finally_depth, 0);
        let (params, parameter_defaults, closure_variadic) = self.closure_parameters(site)?;
        let mut captures = Vec::new();
        if bind_this {
            let from = outer_vars.iter().find(|(name, _)| *name == b"this")
                .map(|(_, index)| *index)
                .ok_or_else(|| err(site, "missing lexical method receiver"))?;
            let target = self.variable(b"this")?;
            crate::memory::reserve(&mut captures, 1, MAX_ARGS)
                .map_err(|_| err(site, "Closure capture capacity"))?;
            captures.push((from, target, false));
        }
        if self.eat(K::Use) {
            self.expect(K::Lp)?;
            if !self.eat(K::Rp) {
                loop {
                    // Reserve an undefined outer register. Creation reads it
                    // by value (warning), or upgrades it to a null reference.
                    let by_reference = self.eat(K::Amp);
                    let token = self.take();
                    let K::Var(name) = token.k else { return Err(err(token.pos, "expected Closure capture")); };
                    if name == b"this" || self.vars.iter().any(|(prior, _)| *prior == name) {
                        return Err(err(token.pos, "duplicate Closure capture"));
                    }
                    let from = match outer_vars.iter().find(|(outer, _)| *outer == name) {
                        Some((_, slot)) => *slot,
                        None if parent_arrow.is_some() => self.hoist_into_arrow_parent(
                            name, token.pos, &mut outer_vars, &mut outer_slots, &mut parent_arrow,
                        )?,
                        None if self.php_diagnostics && outer_slots<self.limits.slots=>{
                            crate::memory::reserve(&mut outer_vars,1,self.limits.slots).map_err(|_|err(token.pos,"Closure capture capacity"))?;
                            outer_vars.push((name,outer_slots));
                            outer_slots+=1;
                            outer_slots-1
                        }
                        None => return Err(err(token.pos, "Closure capture requires a lexical variable")),
                    };
                    if captures.len() >= MAX_ARGS { return Err(err(token.pos, "Closure capture capacity")); }
                    let target = self.variable(name)?;
                    crate::memory::reserve(&mut captures, 1, MAX_ARGS)
                        .map_err(|_| err(token.pos, "Closure capture capacity"))?;
                    captures.push((from, target, by_reference));
                    if self.eat(K::Rp) { break; }
                    self.expect(K::Comma)?;
                    if self.eat(K::Rp) { break; }
                }
            }
        }
        self.closure_return_contract()?;
        self.lexical_class = None;
        let outer_labels=std::mem::take(&mut self.labels);
        let start=self.at;
        // For an unbound lambda the receiver slot may be supplied later by
        // bindTo or call. It is never an alias of the creating frame.
        if !static_binding && !bind_this && self.linking && self.php_diagnostics &&
           self.ts.windows(2).any(|w|matches!((w[0].k,w[1].k),(K::Member,K::Name(n)) if n.eq_ignore_ascii_case(b"bindTo")||n.eq_ignore_ascii_case(b"call"))||matches!((w[0].k,w[1].k),(K::Scope,K::Name(n)) if n.eq_ignore_ascii_case(b"bind"))){
            self.closure_this=true;
            self.variable(b"this")?;
            self.optional_receiver=true;
        }
        self.block(depth + 1)?;
        identity.receiver=self.vars.iter().find(|(n,_)|*n==b"this").map(|v|v.1);
        identity.uses_this=self.ts[start..self.at].iter().any(|t|t.k==K::Var(b"this"));
        self.resolve_labels()?;self.labels=outer_labels;
        let end = self.ts[self.at - 1].pos;
        self.emit_return(None, end)?;
        let extra = temporary_lifetime::lower_all(&mut self.code, self.slots,
            &self.vars, self.limits.instructions - self.emitted, site, &mut self.sites)?;
        self.emitted += extra;
        if identity.receiver.is_some() {
            let receiver = self.vars.iter().find(|(name, _)| *name == b"this")
                .map(|(_, slot)| *slot).ok_or_else(|| err(site, "missing Closure receiver"))?;
            if !temporary_lifetime::immutable_receiver(&self.code, receiver) {
                return Err(err(site, "cannot modify or alias this"));
            }
        }
        let code = std::mem::replace(&mut self.code, outer_code);
        let slots = std::mem::replace(&mut self.slots, outer_slots);
        let variables = std::mem::replace(&mut self.vars, outer_vars);
        let sites = std::mem::replace(&mut self.sites, outer_sites);
        self.arrow_capture = parent_arrow;
        self.in_method = enclosing_method;
        self.method_body = enclosing_method_body;
        self.lexical_class = enclosing_class;
        self.closure_this = enclosing_this;
        self.optional_receiver=outer_optional;
        let return_type = self.return_type.take();
        self.return_type = outer_return;
        self.closure_type_scope = outer_type_scope;
        let _ = self.closure_lines.pop();
        self.loops = outer_loops;
        self.protected_depth = outer_protected;
        self.finally_depth = outer_finally;
        crate::memory::reserve(&mut self.symbols, 1, MAX_FUNCTIONS)
            .map_err(|_| err(site, "Closure function capacity"))?;
        let function = self.symbols.len();
        self.symbols.push(Symbol {
            declaration_line:self.line(site),name: b"{closure}", source_name: b"{closure}", class: None,
            function: Some(Function { code, slots, params, ref_mask: 0 }),
            variables, sites, parameter_defaults, return_type, closure_variadic, closure_identity: Some(identity),
        });
        let dst = self.slot()?;
        self.emit_at(I::CreateClosure { dst, function, captures }, site, 0)?;
        Ok(dst)
    }

    /// PHP arrow functions capture the *used* enclosing variables by value
    /// at creation. The expression executes in an independent frame, with a
    /// fresh copy of each captured value at every invocation.
    ///
    /// Nested arrow functions propagate free variables through all parent
    /// arrow scopes, including an immutable `$this` receiver from a method.
    fn arrow_function(&mut self, depth: usize, site: usize, static_binding: bool) -> Result<usize, CompileError> {
        self.depth(depth)?;
        let enclosing_method = self.in_method;
        let enclosing_method_body = self.method_body;
        let enclosing_class = self.lexical_class;
        let enclosing_this = self.closure_this;
        let outer_optional=std::mem::take(&mut self.optional_receiver);
        let outer_type_scope = self.closure_type_scope;
        self.closure_type_scope = enclosing_class.or(outer_type_scope);
        let bind_this = !static_binding && (enclosing_method || enclosing_this);
        let mut parent_arrow = self.arrow_capture.take();
        let outer_vars = std::mem::take(&mut self.vars);
        self.in_method = false;
        self.method_body = false;
        self.lexical_class = self.closure_type_scope;
        self.closure_this = bind_this;
        let outer_code = std::mem::take(&mut self.code);
        let mut outer_slots = std::mem::take(&mut self.slots);
        let outer_sites = std::mem::take(&mut self.sites);
        let outer_return = self.return_type.take();
        let mut identity = self.closure_identity(site, bind_this)?;
        identity.is_static=static_binding;
        let outer_loops = std::mem::take(&mut self.loops);
        let outer_protected = std::mem::replace(&mut self.protected_depth, 0);
        let outer_finally = std::mem::replace(&mut self.finally_depth, 0);
        let (params, parameter_defaults, closure_variadic) = self.closure_parameters(site)?;
        self.closure_return_contract()?;
        self.lexical_class = None;
        self.expect(K::Arrow)?;
        // Parameters exist before capture detection. A free variable from a
        // grandparent is *visible*, but cannot be used as a source register
        // until hoisted through the parent arrow's frame. Sibling/parameter
        // spelling always shadows an ancestor of the same name.
        let mut remote_variables = Vec::new();
        if let Some(parent) = parent_arrow.as_ref() {
            for name in parent.outer_variables.iter().map(|(name, _)| *name)
                .chain(parent.remote_variables.iter().copied())
            {
                if !outer_vars.iter().any(|(local, _)| *local == name)
                    && !remote_variables.contains(&name)
                {
                    crate::memory::reserve(&mut remote_variables, 1, self.limits.slots)
                        .map_err(|_| err(site, "arrow scope capacity"))?;
                    remote_variables.push(name);
                }
            }
        }
        self.arrow_capture = Some(ArrowCapture {
            outer_variables: outer_vars,
            remote_variables,
            captures: Vec::new(),
            unresolved: Vec::new(),
        });
        // A method-bound arrow carries its receiver even if its immediate
        // expression only creates another closure which uses that receiver.
        if bind_this { identity.receiver=Some(self.variable(b"this")?); }
        let expression_start=self.at;
        let before = self.code.len();
        let result = self.expr(0,depth+1)?;
        identity.uses_this=self.ts[expression_start..self.at].iter().any(|t|t.k==K::Var(b"this"));
        if self.return_type.as_ref().is_some_and(|contract| return_types::is_builtin(contract, Builtin::Void)) {
            let literal_null = matches!(&self.code[before..], [I::Const { value: Value::Null, .. }]);
            let hint = if literal_null { b" (did you mean \"return;\" instead of \"return null;\"?)".as_slice() } else { b"" };
            return Err(self.declaration_error(site, false, &[b"A void function must not return a value", hint]));
        }
        let never = self.return_type.as_ref().is_some_and(|contract| return_types::is_builtin(contract, Builtin::Never));
        self.emit_return(if never { None } else { Some(result) }, site)?;
        let extra = temporary_lifetime::lower_all(&mut self.code,self.slots,
            &self.vars,self.limits.instructions-self.emitted,site,&mut self.sites)?;
        self.emitted += extra;
        // Resolve every transitive reference before emitting the closure IR.
        // This also recursively creates pending captures in ancestor arrows
        // without confusing their function-local slot numbering.
        let mut scope = self.arrow_capture.take().ok_or_else(|| err(site, "arrow capture scope lost"))?;
        let mut outer_vars = std::mem::take(&mut scope.outer_variables);
        for (name, index) in std::mem::take(&mut scope.unresolved) {
            let from = self.hoist_into_arrow_parent(
                name, site, &mut outer_vars, &mut outer_slots, &mut parent_arrow,
            )?;
            let capture = scope.captures.get_mut(index)
                .ok_or_else(|| err(site, "invalid transitive arrow capture"))?;
            capture.0 = from;
        }
        if scope.captures.iter().any(|&(from, _, _)| from == usize::MAX) {
            return Err(err(site, "unresolved arrow source register"));
        }
        if bind_this {
            let receiver = self.vars.iter().find(|(name, _)| *name == b"this")
                .map(|(_, slot)| *slot).ok_or_else(|| err(site, "missing Closure receiver"))?;
            if !temporary_lifetime::immutable_receiver(&self.code, receiver) {
                return Err(err(site, "cannot modify or alias this"));
            }
        }
        let code = std::mem::replace(&mut self.code,outer_code);
        let slots = std::mem::replace(&mut self.slots,outer_slots);
        let variables = std::mem::take(&mut self.vars);
        let sites = std::mem::replace(&mut self.sites,outer_sites);
        self.vars = outer_vars;
        self.arrow_capture = parent_arrow;
        self.in_method = enclosing_method;
        self.method_body = enclosing_method_body;
        self.lexical_class = enclosing_class;
        self.closure_this = enclosing_this;
        self.optional_receiver=outer_optional;
        let return_type = self.return_type.take();
        self.return_type = outer_return;
        self.closure_type_scope = outer_type_scope;
        let _ = self.closure_lines.pop();
        self.loops = outer_loops;
        self.protected_depth = outer_protected;
        self.finally_depth = outer_finally;
        crate::memory::reserve(&mut self.symbols,1,MAX_FUNCTIONS)
            .map_err(|_|err(site,"arrow function capacity"))?;
        let function = self.symbols.len();
        self.symbols.push(Symbol {
            declaration_line:self.line(site),name:b"{closure}",source_name:b"{closure}",class:None,
            function:Some(Function {code,slots,params,ref_mask:0}),
            variables,sites,parameter_defaults,return_type,closure_variadic,closure_identity:Some(identity),
        });
        let dst = self.slot()?;
        self.emit_at(I::CreateClosure {dst,function,captures:scope.captures},site,0)?;
        Ok(dst)
    }

    fn declaration(&mut self)->Result<(),CompileError>{self.declaration_inner(None, false).map(|_|())}
    fn declaration_inner(&mut self,class:Option<usize>, is_static:bool)->Result<usize,CompileError>{
        let declaration_pos = self.cur().pos;
        self.expect(K::Function)?; let t=self.take();
        let K::Name(name)=t.k else{return Err(err(t.pos,"expected supported function name"));};
        let id=self.symbol_in(name,class)?;
        self.symbols[id].declaration_line=self.line(declaration_pos);
        if self.symbols[id].function.is_some(){return Err(err(t.pos,"duplicate function"));}
        let method_index = if let Some(class) = class {
            Some(self.class_plans[class].methods.iter().position(|method| method.name.eq_ignore_ascii_case(name))
                .ok_or_else(|| err(t.pos, "method parameter predeclaration mismatch"))?)
        } else { None };
        // Top-level unconditional declarations compile into independent code and local slots.
        let main_labels=std::mem::take(&mut self.labels);let main_vars=std::mem::take(&mut self.vars); let main_code=std::mem::take(&mut self.code);
        let main_slots=std::mem::take(&mut self.slots);
        let main_sites=std::mem::take(&mut self.sites);
        self.expect(K::Lp)?; let mut params=0; let mut ref_mask=0u32;
        self.lexical_class=class;
        self.named_callable=Some((class,name));
        self.method_body=class.is_some();
        self.in_method=self.method_body && !is_static;
        self.closure_this=false;
        let constructor = self.in_method && name.eq_ignore_ascii_case(execution::classes::CONSTRUCTOR_NAME);
        if self.in_method{self.variable(b"this")?;params=1;}
        let mut parameter_defaults = Vec::new();
        if !self.eat(K::Rp){loop{
            let typed = if let Some(end) = parameters::scan_prefix(&self.ts, self.at) {
                let contract = if let (Some(class), Some(index)) = (class, method_index) {
                    let parameter = params - usize::from(self.in_method);
                    let contract = self.class_plans[class].methods[index].parameter_contracts[parameter].take()
                        .ok_or_else(|| self.error("method parameter contract missing"))?;
                    self.at = end;
                    contract
                } else {
                    let (contract, _) = return_types::parse_parameter(self, declaration_pos)?;
                    if self.at != end { return Err(self.error("parameter type signature mismatch")); }
                    contract
                };
                Some(contract)
            } else { None };
            let scalar = typed.as_ref().and_then(parameters::scalar);
            let by_ref=self.eat(K::Amp); let rest=self.eat(K::Ellipsis);if rest && by_ref{return Err(self.error("variadic reference unsupported"));} let t=self.take(); let K::Var(n)=t.k else{return Err(err(t.pos,"expected parameter"));};
            if typed.is_some() && class.is_some() && (by_ref || !self.php_diagnostics && name.eq_ignore_ascii_case(classes::CALL_STATIC)) {
                return Err(err(t.pos, "typed method reference or magic parameter unsupported"));
            }
            if by_ref && typed.is_some() && scalar.is_none() {
                return Err(err(t.pos, "general typed reference parameter unsupported"));
            }
            if class.is_none() && scalar.is_none() {
                if let Some(contract) = &typed { self.class_metadata(parameters::metadata_cost(contract, 0, t.pos)?)?; }
            }
            if params>=MAX_ARGS || self.vars.iter().any(|(name,_)|*name==n) || n==b"this" {return Err(err(t.pos,"duplicate or too many parameters"));}
            if class.is_some() && ((by_ref && !constructor) || rest
                || (name.eq_ignore_ascii_case(classes::CALL_STATIC) && self.cur().k == K::Assign)) {
                return Err(err(t.pos, "method parameter form unsupported"));
            }
            if by_ref {ref_mask |= 1u32 << params;}
            let slot = self.variable(n)?; params+=1;
            if !rest && self.eat(K::Assign) {
                if by_ref {return Err(self.error("default reference parameter unsupported"));}
                let value = self.default_value()?;
                if let Some(contract) = &typed {
                    parameters::validate_default(self, contract, &value, n, declaration_pos, t.pos)?;
                }
                self.retain_parameter_default(&mut parameter_defaults, value)?;
            }
            if let Some(contract) = typed {
                let name = ByteString::from_bytes(n, self.limits.string_bytes)
                    .map_err(|_| err(t.pos, "parameter name capacity"))?;
                if let Some(contract) = scalar {
                    self.emit_at(I::VerifyParameter { slot, name, contract, variadic: rest, by_ref }, declaration_pos, 0)?;
                } else {
                    self.emit_at(I::VerifyGeneralParameter { slot, name,
                        contract: execution::GeneralParameterType { contract }, variadic: rest }, declaration_pos, 0)?;
                }
            }
            if rest {self.eat(K::Comma);self.expect(K::Rp)?;break;}
            if self.eat(K::Rp){break;} self.expect(K::Comma)?; if self.eat(K::Rp){break;}
        }}
        if self.eat(K::Colon) {
            if let Some(class) = class {
                if constructor {
                    let owner = self.class_plans[class].name;
                    return Err(self.declaration_error(t.pos, false,
                        &[b"Method ", owner, b"::", name, b"() cannot declare a return type"]));
                }
                if !self.php_diagnostics && name.eq_ignore_ascii_case(classes::CALL_STATIC) {
                    return Err(err(t.pos, "typed magic method unsupported"));
                }
            }
            let contract = if let Some(class)=class {
                let index=self.class_plans[class].methods.iter().position(|method|method.name.eq_ignore_ascii_case(name))
                    .ok_or_else(||err(t.pos,"method return predeclaration mismatch"))?;
                let method=&mut self.class_plans[class].methods[index];
                self.at=method.signature_end;
                method.return_contract.take().ok_or_else(||err(t.pos,"method return contract missing"))?
            } else { return_types::parse(self)? };
            self.return_type = Some(contract);
        }
        if let Some(message)=self.attributes.notice(declaration_pos,class.map(|c|self.class_plans[c].name),name)?{
            if self.handlers.is_some(){
                let src=self.constant(Value::Bytes(message))?;
                self.diagnostic_event(execution::DiagnosticEvent::DeprecatedCall,src,None,declaration_pos)?;
                self.emit(I::Clear{slot:src})?;
            }else{
                self.emit(I::Deprecation{message})?;
            }
        }
        self.block(1)?;
        self.resolve_labels()?;self.labels=main_labels;
        let end = self.ts[self.at - 1].pos;
        self.emit_return(None, end)?;
        let pos=self.cur().pos;
        let extra=temporary_lifetime::lower_all(&mut self.code,self.slots,&self.vars,self.limits.instructions-self.emitted,pos,&mut self.sites)?;
        self.emitted+=extra;
        let code=std::mem::replace(&mut self.code,main_code);
        let slots=std::mem::replace(&mut self.slots,main_slots);
        self.symbols[id].variables=std::mem::replace(&mut self.vars,main_vars);
        self.symbols[id].sites=std::mem::replace(&mut self.sites,main_sites);
        self.symbols[id].source_name=name;
        self.symbols[id].return_type=self.return_type.take();
        self.symbols[id].parameter_defaults=parameter_defaults;
        self.symbols[id].function=Some(Function{code,slots,params,ref_mask});self.in_method=false;self.method_body=false;self.lexical_class=None;self.closure_this=false;self.named_callable=None;Ok(id)
    }
    fn emit_return(&mut self, src: Option<usize>, pos: usize) -> Result<(), CompileError> {
        let src = if self.return_type.as_ref().is_some_and(|contract| !return_types::is_builtin(contract, Builtin::Void)) {
            let dst = self.slot()?;
            self.emit_at(I::VerifyReturn { src, dst }, pos, 0)?;
            dst
        } else if let Some(src) = src {
            src
        } else {
            self.constant(Value::Null)?
        };
        self.emit(I::Return { src })?;
        Ok(())
    }
    fn block(&mut self,d:usize)->Result<(),CompileError>{
        self.depth(d)?;self.expect(K::Lb)?;
        while !self.eat(K::Rb) {if self.cur().k==K::Eof{return Err(self.error("unterminated block"));}self.statement(d)?;}
        Ok(())
    }
    fn control_body(&mut self, depth: usize) -> Result<(), CompileError> {
        if self.cur().k == K::Lb {
            self.block(depth)
        } else {
            self.statement(depth)
        }
    }
    fn condition(&mut self,d:usize)->Result<usize,CompileError>{self.expect(K::Lp)?;let s=self.expr(0,d)?;self.expect(K::Rp)?;Ok(s)}
    fn named_slot(&mut self)->Result<usize,CompileError>{
        let t=self.take(); if let K::Var(n)=t.k {self.variable(n)}else{Err(err(t.pos,"expected variable"))}
    }
    fn reference_source(&mut self,dst:usize,d:usize)->Result<(),CompileError>{
        if !self.global_returns.is_empty() && self.returned_reference(dst,d)? {return Ok(())}
        let src=self.named_slot()?;
        if self.immutable_this(src) && !matches!(self.cur().k, K::Member | K::Ls) {
            return Err(self.error("cannot bind this as reference"));
        }
        if self.eat(K::Member){let name=self.property_name()?;self.emit(I::PropertyAlias{dst,object:src,name})?;}
        else if self.eat(K::Ls){
            self.depth(d)?;let (parents,key)=self.write_path_impl(d,true)?;
            let key=key.ok_or_else(||self.error("reference append unsupported"))?;
            match parents.as_slice(){
                []=>{self.emit(I::ElementAlias{dst,array:src,key})?;},
                [parent]=>{self.emit(I::ElementPathAlias{dst,array:src,parent:*parent,key})?;},
                _=>return Err(self.error("nested reference path depth unsupported")),
            }
        }
        else{self.emit(I::BindAlias{dst,src})?;}
        Ok(())
    }
    // The initial '[' was consumed by the caller. Intermediate append remains unsupported.
    // The two-dimensional read has no intermediate Value::Array owner.
    // Only side-effect-free atomic keys are accepted for this read lowering.
    fn read_dimension(&mut self,root:usize,d:usize,quiet:bool)->Result<usize,CompileError>{
        let start=self.at;let first=self.expr(0,d)?;let f=self.key_form(start,self.at);self.expect(K::Rs)?;
        if self.nested_paths && self.eat(K::Ls){
            let start=self.at;let key=self.expr(0,d)?;let k=self.key_form(start,self.at);self.expect(K::Rs)?;
            if f>1||k>1||self.cur().k==K::Ls{return Err(self.error("nested read requires two atomic keys"));}
            let dst=self.slot()?;self.emit(I::ElementPathGet{dst,array:root,parent:first,key,quiet})?;Ok(dst)
        }else{
            let dst=self.slot()?;self.emit(if quiet{I::QuietArrayGet{dst,array:root,key:first}}else{I::ArrayGet{dst,array:root,key:first}})?;Ok(dst)
        }
    }
    // 0: literal, 1: live variable, 2: postfix snapshot, 3: other expression.
    fn key_form(&self,start:usize,end:usize)->u8{
        let ts=&self.ts[start..end];
        match ts{
            [Token{k:K::Var(_),..}]=>1,
            [Token{k:K::Num(_)|K::Str(_,_)|K::True|K::False|K::Null,..}]=>0,
            [Token{k:K::Add|K::Sub,..},Token{k:K::Num(_),..}]=>0,
            [Token{k:K::Var(_),..},Token{k:K::Inc|K::Dec,..}]=>2,
            _=>3,
        }
    }
    fn write_path(&mut self,d:usize)->Result<(Vec<usize>,Option<usize>),CompileError>{self.write_path_impl(d,false)}
    fn write_path_impl(&mut self,d:usize,reference_source:bool)->Result<(Vec<usize>,Option<usize>),CompileError>{
        let mut form=0;
        let mut key=if self.eat(K::Rs){None}else{let start=self.at;let k=self.expr(0,d+1)?;form=self.key_form(start,self.at);self.expect(K::Rs)?;Some(k)};
        let first_form=form;
        let mut parents=Vec::new();
        while self.eat(K::Ls) {
            let k=key.ok_or_else(||self.error("intermediate append unsupported"))?;
            crate::memory::reserve(&mut parents,1,crate::array::MAX_ARRAY_DEPTH-1).map_err(|_|self.error("array path limit"))?;
            parents.push(k);
            key=if self.eat(K::Rs){form=0;None}else{let start=self.at;let k=self.expr(0,d+1)?;form=self.key_form(start,self.at);self.expect(K::Rs)?;Some(k)};
        }
        if self.nested_paths && !parents.is_empty(){
            let atomic=first_form<=1&&form<=1;
            // Postfix operands are snapshots. Do not combine a live variable
            // key with a mutating key (it may alias that same cell).
            let snapshots=reference_source&&first_form<=2&&form<=2&&first_form!=1&&form!=1;
            if parents.len()!=1||!(atomic||snapshots){return Err(self.error("nested path requires bounded atomic keys"));}
        }
        Ok((parents,key))
    }
    fn unset_keys(&mut self,d:usize)->Result<Vec<usize>,CompileError>{
        let mut keys=Vec::new();let mut atomic=true;
        loop {
            let start=self.at;let k=self.expr(0,d+1)?;atomic &= self.key_form(start,self.at)<=1;self.expect(K::Rs)?;
            crate::memory::reserve(&mut keys,1,crate::array::MAX_ARRAY_DEPTH).map_err(|_|self.error("array path limit"))?;
            keys.push(k);
            if !self.eat(K::Ls){break;}
        }
        if self.nested_paths&&keys.len()>1&&(keys.len()!=2||!atomic){return Err(self.error("nested unset requires atomic keys"));}
        Ok(keys)
    }
    fn begin_loop(&mut self,head:usize,cleanup:Option<(usize,usize)>)->Result<(),CompileError>{
        crate::memory::reserve(&mut self.loops,1,DEPTH+1).map_err(|_|self.error("loop capacity"))?;
        self.loops.push(LoopContext{protected_depth:self.protected_depth,finally_depth:self.finally_depth,head,breaks:Vec::new(),cleanup,is_switch:false,switch_temp:None}); Ok(())
    }
    fn end_loop(&mut self)->Result<(),CompileError>{
        let ctx=self.loops.pop().ok_or_else(||self.error("invalid loop context"))?;
        for j in ctx.breaks {self.patch(j)?;} Ok(())
    }
    // Shared update lowering. Discarded results need no temporary.
    fn increment(&mut self,dst:usize,k:K<'a>)->Result<(),CompileError>{
        if self.immutable_this(dst) { return Err(self.error("cannot modify this")); }
        if self.handlers.is_some()&&!self.in_method {
            let site=self.ts[self.at.saturating_sub(1)].pos;
            let old=self.handler_read(dst,site)?;
            self.handler_update(dst,old,k,site)?;
            return Ok(())
        }
        let op=if k==K::Inc {Op::IncrementNumeric}else{Op::DecrementNumeric};
        let one=self.constant(Value::Int(1))?;
        self.emit(I::Binary{dst,op,left:dst,right:one})?;Ok(())
    }
    // Token-only lookahead: never emit or evaluate an index twice.
    // Only a variable or one static property may root a dimension path.
    fn path_update_ahead(&self)->bool{
        let mut at=self.at;
        let mut path=false;
        if self.ts.get(at).is_some_and(|t|t.k==K::Member){
            at+=1;
            if !self.ts.get(at).is_some_and(|t|matches!(t.k,K::Name(_))){return false;}
            at+=1;path=true;
        }
        while self.ts.get(at).is_some_and(|t|t.k==K::Ls){
            path=true;at+=1;let mut depth=1usize;
            while depth!=0 {
                match self.ts.get(at).map(|t|t.k){
                    Some(K::Ls)=>depth+=1,Some(K::Rs)=>depth-=1,
                    Some(K::Eof)|None=>return false,_=>{},
                }
                at+=1;
            }
        }
        path && self.ts.get(at).is_some_and(|t|matches!(t.k,K::Inc|K::Dec))
    }
    // Recognize a supported lvalue without executing its keys during lookahead.
    fn assignment_ahead(&self,mut at:usize)->bool {
        if self.ts.get(at).is_some_and(|t|t.k==K::Member) {
            at+=1;
            if !self.ts.get(at).is_some_and(|t|matches!(t.k,K::Name(_))) {return false;}
            at+=1;
        }
        while self.ts.get(at).is_some_and(|t|t.k==K::Ls) {
            at+=1;let mut depth=1usize;
            while depth!=0 {
                match self.ts.get(at).map(|t|t.k) {
                    Some(K::Ls)=>depth+=1,Some(K::Rs)=>depth-=1,
                    Some(K::Eof)|None=>return false,_=>{},
                }
                at+=1;
            }
        }
        self.ts.get(at).is_some_and(|t|matches!(t.k,K::Assign|K::Update(_)|K::CoalesceAssign))
    }
    fn assignment_store(&mut self,root:usize,name:Option<ByteString>,parents:Vec<usize>,key:Option<usize>,dimension:bool,src:usize,site:usize)->Result<(),CompileError> {
        let instruction = if let Some(name) = name {
            if dimension { I::PropertyArraySet { object: root, name, parents, key, src } }
            else { I::PropertySet { object: root, name, src } }
        } else if dimension {
            if parents.is_empty() { I::ArraySet { array: root, key, src } }
            else { I::ArrayPathSet { array: root, parents, key, src } }
        } else { I::Copy { dst: root, src } };
        if dimension && key.is_none() {
            self.emit_at(instruction, site, 0)?;
        } else {
            self.emit(instruction)?;
        }
        Ok(())
    }
    // A result register is independent of the mutable destination. For simple
    // dimension assignment the VM chooses the result (byte vs assigned value).
    // Live key registers must not be changed during RHS evaluation. Restrict
    // nested writes to side-effect-free scalar expressions in fresh slots.
    fn nested_rhs(&self,parents:&[usize],start:usize,first_slot:usize,first_names:usize)->Result<(),CompileError>{
        if !self.nested_paths||parents.is_empty(){return Ok(());}
        if self.vars.len()!=first_names{return Err(self.error("nested RHS introduces a variable"));}
        for i in &self.code[start..]{
            let dst=match i{
                I::Const{dst,..}|I::Copy{dst,..}|I::ArrayGet{dst,..}|I::QuietArrayGet{dst,..}
                |I::ElementPathGet{dst,..}|I::Binary{dst,..}|I::Unary{dst,..}|I::Cast{dst,..}
                |I::Truth{dst,..}|I::Presence{dst,..}|I::ArrayCount{dst,..}|I::StringLength{dst,..}|I::StringRepeat{dst,..}|I::Bin2Hex{dst,..}|I::StringCompare{dst,..}|I::InstanceOf{dst,..}|I::GetClass{dst,..}|I::TypeInspect{dst,..}|I::Interpolate{dst,..}=>*dst,
                _=>return Err(self.error("nested write RHS requires pure scalar expression")),
            };
            if dst<first_slot{return Err(self.error("nested write RHS changes a variable"));}
        }
        Ok(())
    }
    fn assignment_expression(&mut self,root:usize,d:usize)->Result<usize,CompileError> {
        self.depth(d)?;
        let site = self.ts[self.at - 1].pos;
        let name=if self.eat(K::Member){Some(self.property_name()?)}else{None};
        let dimension=self.eat(K::Ls);
        if name.is_none() && !dimension && self.immutable_this(root) {
            return Err(self.error("cannot modify this"));
        }
        let (parents,key)=if dimension {self.write_path(d)?}else{(Vec::new(),None)};
        let op=self.take().k;
        let result=self.slot()?;
        let readback=if self.typed_properties && !dimension {name.as_ref().map(ByteString::share)}else{None};
        match op {
            K::Assign=>{
                if self.eat(K::Amp) {
                    if !self.php_diagnostics || dimension {
                        return Err(self.error("reference assignment expression unsupported"));
                    }
                    // Pin the reference through finalization. A destructor may
                    // mutate its payload when we drop the old destination.
                    let src=self.slot()?;
                    self.reference_source(src,d+1)?;
                    if let Some(name)=name {
                        self.emit(I::PropertyBind{object:root,name,src})?;
                    } else {
                        self.emit(I::BindAlias{dst:root,src})?;
                    }
                    if self.destructors && !self.method_body && !self.in_method {
                        self.drain(false,site)?;
                    }
                    self.emit(I::Copy{dst:result,src})?;
                    self.emit(I::Clear{slot:src})?;
                    return Ok(result);
                }
                let start=self.code.len();let first=self.slots;let first_names=self.vars.len();let src=self.expr(prec::ASSIGN,d+1)?;self.nested_rhs(&parents,start,first,first_names)?;
                if let Some(key)=key {
                    self.emit(I::DimensionAssign{root,property:name,parents,key,src,result:Some(result)})?;
                }else{
                    self.emit(I::Copy{dst:result,src})?;
                    self.assignment_store(root,name,parents,key,dimension,result,site)?;
                    if let Some(name)=readback { self.emit(I::PropertyGet {dst:result,object:root,name})?; }
                }
            },
            K::Update(op)=>{
                if dimension && key.is_none(){return Err(self.error("compound assignment append unsupported"));}
                let start=self.code.len();let first=self.slots;let first_names=self.vars.len();let right=self.expr(prec::ASSIGN,d+1)?;self.nested_rhs(&parents,start,first,first_names)?;
                if !dimension && name.is_none(){
                    self.emit(I::Binary{dst:root,op,left:root,right})?;
                    self.emit(I::Copy{dst:result,src:root})?;
                }else{
                    let value=self.assignment_read(root,name.as_ref(),&parents,key,false)?;
                    self.emit(I::Binary{dst:value,op,left:value,right})?;
                    self.assignment_store(root,name,parents,key,dimension,value,site)?;
                    if let Some(name)=readback { self.emit(I::PropertyGet {dst:result,object:root,name})?; }
                    else {self.emit(I::Copy{dst:result,src:value})?;}
                    self.emit(I::Clear{slot:value})?;
                }
            },
            K::CoalesceAssign=>{
                if dimension && key.is_none(){return Err(self.error("coalesce append unsupported"));}
                let value=self.assignment_read(root,name.as_ref(),&parents,key,true)?;
                let test=self.slot()?;
                self.emit(I::Presence{dst:test,src:value,empty:false})?;
                let missing=self.emit(I::JumpIfFalse{src:test,target:0})?;
                self.emit(I::Copy{dst:result,src:value})?;
                if value!=root{self.emit(I::Clear{slot:value})?;}
                let end=self.emit(I::Jump{target:0})?;self.patch(missing)?;
                if value!=root{self.emit(I::Clear{slot:value})?;}
                let start=self.code.len();let first=self.slots;let first_names=self.vars.len();let src=self.expr(prec::ASSIGN,d+1)?;self.nested_rhs(&parents,start,first,first_names)?;
                self.emit(I::Copy{dst:result,src})?;
                self.assignment_store(root,name,parents,key,dimension,result,site)?;
                if let Some(name)=readback { self.emit(I::PropertyGet {dst:result,object:root,name})?; }
                self.patch(end)?;
            },
            _=>return Err(self.error("expected assignment operator")),
        }
        Ok(result)
    }
    fn assignment_read(&mut self,root:usize,name:Option<&ByteString>,parents:&[usize],key:Option<usize>,quiet:bool)->Result<usize,CompileError>{
        if self.nested_paths&&name.is_none(){if let ([parent],Some(key))=(parents,key){
            let dst=self.slot()?;self.emit(I::ElementPathGet{dst,array:root,parent:*parent,key,quiet})?;return Ok(dst);
        }}
        let mut value=root;
        if let Some(n)=name{
            value=self.slot()?;
            self.emit(if quiet {I::QuietPropertyGet{dst:value,object:root,name:n.share(),mode:execution::QuietPropertyMode::Value}}else{I::PropertyGet{dst:value,object:root,name:n.share()}})?;
        }
        for index in parents.iter().copied().chain(key){
            let next=self.slot()?;
            self.emit(if quiet{I::QuietArrayGet{dst:next,array:value,key:index}}else{I::ArrayGet{dst:next,array:value,key:index}})?;
            if value!=root{self.emit(I::Clear{slot:value})?;}
            value=next;
        }
        Ok(value)
    }
    // Existing lvalue path instructions perform the write-through (including
    // property aliases and COW). Key expressions execute once; simple variable
    // keys remain live, consistently with the existing write-path lowering.
    fn compound_update(&mut self,root:usize,prefix:Option<K<'a>>,d:usize)->Result<usize,CompileError>{
        self.depth(d)?;
        let name=if self.eat(K::Member){Some(self.property_name()?)}else{None};
        let (parents,key)=if self.eat(K::Ls){
            let (parents,key)=self.write_path(d)?;
            if key.is_none(){return Err(self.error("update append unsupported"));}
            (parents,key)
        }else{(Vec::new(),None)};
        if name.is_none() && key.is_none(){return Err(self.error("expected compound update path"));}
        let k=if let Some(k)=prefix{k}else{let k=self.take().k;if !matches!(k,K::Inc|K::Dec){return Err(self.error("expected update operator"));}k};
        if matches!(self.cur().k,K::Ls|K::Member|K::NullsafeMember|K::Inc|K::Dec){return Err(self.error("chained update unsupported"));}
        let value=self.assignment_read(root,name.as_ref(),&parents,key,false)?;
        let readback=if self.typed_properties && key.is_none(){name.as_ref().map(ByteString::share)}else{None};
        let result=self.slot()?;
        if prefix.is_none(){self.emit(I::Copy{dst:result,src:value})?;}
        if self.typed_properties && key.is_none(){
            if let Some(n)=&name{ self.emit(I::PropertyUpdateGuard{object:root,name:n.share(),value,increment:k==K::Inc})?; }
        }
        self.increment(value,k)?;
        if let Some(name)=name{
            if key.is_some(){self.emit(I::PropertyArraySet{object:root,name,parents,key,src:value})?;}
            else{self.emit(I::PropertySet{object:root,name,src:value})?;}
        }else if parents.is_empty(){self.emit(I::ArraySet{array:root,key,src:value})?;}
        else{self.emit(I::ArrayPathSet{array:root,parents,key,src:value})?;}
        if prefix.is_some(){
            if let Some(name)=readback {self.emit(I::PropertyGet {dst:result,object:root,name})?;}
            else {self.emit(I::Copy{dst:result,src:value})?;}
        }
        self.emit(I::Clear{slot:value})?;
        Ok(result)
    }
    // Discarded compound results use the same read/write contract without
    // allocating a result register. RHS executes before the supported fetch.
    fn compound_path_assignment(&mut self,root:usize,name:Option<ByteString>,parents:Vec<usize>,key:Option<usize>,op:Op,d:usize)->Result<(),CompileError>{
        if name.is_none() && key.is_none(){return Err(self.error("compound assignment append unsupported"));}
        let start=self.code.len();let first=self.slots;let first_names=self.vars.len();let right=self.expr(0,d)?;self.nested_rhs(&parents,start,first,first_names)?;
        self.expect(K::Semi)?;
        let value=self.assignment_read(root,name.as_ref(),&parents,key,false)?;
        self.emit(I::Binary{dst:value,op,left:value,right})?;
        self.assignment_store(root,name,parents,key,key.is_some(),value,self.cur().pos)?;
        self.emit(I::Clear{slot:value})?;
        Ok(())
    }
    // Result temporaries must never alias the variable being updated.
    // Keep the established statement lowering for discarded results.
    fn update_expression(&mut self,target:usize,k:K<'a>,prefix:bool)->Result<usize,CompileError>{
        if matches!(self.cur().k,K::Ls|K::Member|K::NullsafeMember|K::Inc|K::Dec){
            return Err(self.error("compound or chained update expression unsupported"));
        }
        let result=self.slot()?;
        if self.handlers.is_some()&&!self.in_method {
            let site=self.ts[self.at.saturating_sub(1)].pos;
            let old=self.handler_read(target,site)?;
            self.handler_update(target,old,k,site)?;
            self.emit(I::Copy{dst:result,src:if prefix{target}else{old}})?;
            return Ok(result)
        }
        if !prefix {self.emit(I::Copy{dst:result,src:target})?;}
        self.increment(target,k)?;
        if prefix {self.emit(I::Copy{dst:result,src:target})?;}
        Ok(result)
    }
    // Emit a quiet read of an already-evaluated lvalue path. Variable key
    // registers remain live across RHS evaluation, as in ordinary path writes.
    fn coalesce_guard(&mut self,root:usize,name:Option<&ByteString>,parents:&[usize],key:Option<usize>)->Result<usize,CompileError>{
        let src=self.assignment_read(root,name,parents,key,true)?;
        let test=self.slot()?;
        self.emit(I::Presence{dst:test,src,empty:false})?;
        if src!=root {self.emit(I::Clear{slot:src})?;}
        let missing=self.emit(I::JumpIfFalse{src:test,target:0})?;
        let end=self.emit(I::Jump{target:0})?;
        self.patch(missing)?;
        Ok(end)
    }
    fn simple_assignment(&mut self,dst:usize,d:usize,aliases:bool)->Result<(),CompileError>{
        if self.immutable_this(dst) { return Err(self.error("cannot modify this")); }
        match self.take().k {
            K::Inc=>self.increment(dst,K::Inc)?,
            K::Dec=>self.increment(dst,K::Dec)?,
            K::CoalesceAssign=>{let end=self.coalesce_guard(dst,None,&[],None)?;let src=self.expr(0,d+1)?;self.emit(I::Copy{dst,src})?;self.patch(end)?;},
            K::Update(op)=>{let right=self.expr(0,d+1)?;self.emit(I::Binary{dst,op,left:dst,right})?;},
            K::Assign=>{
                if aliases && self.eat(K::Amp){self.reference_source(dst,d+1)?;}
                else{
                    let first=self.slots;
                    let src=self.expr(0,d)?;
                    self.emit(I::Copy{dst,src})?;
                    // Release an allocation temporary once the named variable
                    // owns the instance. Never clear a CV or an alias.
                    let allocated=matches!(self.code.get(self.code.len().saturating_sub(2)),Some(I::ClassNew{dst,..}) if *dst==src);
                    if (self.destructors || allocated) && src>=first && !self.vars.iter().any(|(_,s)|*s==src) {
                        self.emit(I::Clear{slot:src})?;
                    }
                }
            },
            _=>return Err(self.error("expected variable assignment or update")),
        } Ok(())
    }
    fn for_effects(&mut self,d:usize)->Result<(),CompileError>{
        loop {
            let next = self.ts.get(self.at + 1).map(|token| token.k);
            let ends_here = self.ts.get(self.at + 2)
                .is_some_and(|token| matches!(token.k, K::Comma | K::Semi | K::Rp));
            if self.word_logic_ahead() {
                self.discard_expression(d + 1)?;
            } else {
                match (self.cur().k, next) {
                    (K::Inc | K::Dec, Some(K::Var(_))) if ends_here => {
                        let op = self.take().k;
                        let dst = self.named_slot()?;
                        self.increment(dst, op)?;
                    }
                    (K::Var(_), Some(K::Inc | K::Dec)) if ends_here => {
                        let dst = self.named_slot()?;
                        self.simple_assignment(dst, d + 1, false)?;
                    }
                    (K::Var(_), Some(K::Assign | K::Update(_) | K::CoalesceAssign)) => {
                        let dst = self.named_slot()?;
                        self.simple_assignment(dst, d + 1, false)?;
                    }
                    _ => self.discard_expression(d + 1)?,
                }
            }
            if !self.eat(K::Comma){break;}
        } Ok(())
    }
    fn if_chain(&mut self,d:usize,allow_alternative:bool)->Result<(),CompileError>{
        self.depth(d)?;
        let src=self.condition(d)?;let j=self.emit(I::JumpIfFalse{src,target:0})?;
        if self.eat(K::Colon) {
            if !allow_alternative { return Err(self.error("mixed if syntax")); }
            return self.alternative_if(d,j);
        }
        self.control_body(d+1)?;
        if self.eat(K::ElseIf){
            let end=self.emit(I::Jump{target:0})?;self.patch(j)?;self.if_chain(d+1,false)?;self.patch(end)?;
        }else if self.eat(K::Else){
            let end=self.emit(I::Jump{target:0})?;self.patch(j)?;
            if self.eat(K::If){self.if_chain(d+1,true)?;}else{self.control_body(d+1)?;}
            self.patch(end)?;
        }else{self.patch(j)?;}
        Ok(())
    }
    // Detect low-precedence word logic at statement level without executing
    // tokens. Parenthesized/index/array/match expressions have their own Pratt
    // call and do not force materialization of a discarded assignment result.
    fn word_logic_ahead(&self)->bool {
        if !self.has_word_logic{return false;}
        let mut depth=0usize;
        for t in &self.ts[self.at..] {
            match t.k {
                K::Lp|K::Ls|K::Lb=>depth+=1,
                K::Rp|K::Rs|K::Rb=>{if depth==0{return false;}depth-=1;},
                K::Semi|K::Comma if depth==0=>return false,
                K::WordAnd|K::WordOr|K::WordXor if depth==0=>return true,
                K::Eof=>return false,_=>{},
            }
        }
        false
    }
    fn discard_expression(&mut self,d:usize)->Result<(),CompileError>{
        let first_pc = self.code.len();
        let first_slot = self.slots;
        let src = self.expr(0, d)?;
        self.discard_result(src, first_pc, first_slot)
    }
    fn discard_result(&mut self, src: usize, first_pc: usize, first_slot: usize) -> Result<(), CompileError> {
        if !self.vars.iter().any(|(_, slot)| *slot == src) {
            let omit = if self.code.len() > first_pc && src >= first_slot {
                match self.code.last() {
                    Some(I::Const { dst, .. }) if *dst == src => 2,
                    Some(I::StringLength { dst, .. } | I::ArrayCount { dst, .. }
                        | I::Truth { dst, .. } | I::Presence { dst, .. }) if *dst == src => 1,
                    _ => 0,
                }
            } else { 0 };
            self.emit(I::Clear { slot: src })?;
            if omit != 0 {
                // Keep the compiler charge. A discarded scalar temporary
                // owns no payload, and loading a discarded constant is pure.
                let len = self.code.len() - omit;
                self.code.truncate(len);
                self.sites.truncate(self.sites.partition_point(|site| site.pc < len));
            }
        }
        Ok(())
    }
    fn switch_statement(&mut self,d:usize)->Result<(),CompileError>{
        self.depth(d)?;
        let subject=self.condition(d+1)?;
        let alternative=self.eat(K::Colon);
        let close=if alternative {K::EndSwitch} else {self.expect(K::Lb)?;K::Rb};
        // PHP permits one semicolon immediately after the switch opener,
        // including the implicit semicolon of a closing PHP tag.
        self.eat(K::Semi);
        // A CV stays live across case expressions; computed subjects are
        // evaluated once. Only a temporary may be cleared at switch exit.
        let temp=if self.vars.iter().any(|(_,slot)|*slot==subject){None}else{Some(subject)};
        self.begin_loop(0,None)?;
        let ctx=self.loops.last_mut().ok_or_else(||err(0,"switch context"))?;
        ctx.is_switch=true;ctx.switch_temp=temp;
        let mut pending=self.emit(I::Jump{target:0})?;
        let mut default=None;let mut seen=false;
        while !self.eat(close){
            let fall=if seen{Some(self.emit(I::Jump{target:0})?)}else{None};
            self.patch(pending)?;
            let t=self.take();
            match t.k {
                K::Case=>{
                    let right=self.expr(0,d+1)?;self.switch_label_separator()?;
                    let test=self.slot()?;self.emit(I::Binary{dst:test,op:Op::LooseEq,left:subject,right})?;
                    if !self.vars.iter().any(|(_,slot)|*slot==right){self.emit(I::Clear{slot:right})?;}
                    pending=self.emit(I::JumpIfFalse{src:test,target:0})?;
                },
                K::Default=>{
                    if default.is_some(){return Err(err(t.pos,"duplicate switch default"));}
                    self.switch_label_separator()?;pending=self.emit(I::Jump{target:0})?;
                    default=Some(self.code.len());
                },
                _=>return Err(err(t.pos,"expected switch case or default")),
            }
            if let Some(j)=fall{self.patch(j)?;}
            seen=true;
            while !matches!(self.cur().k,K::Case|K::Default) && self.cur().k!=close{
                if self.cur().k==K::Eof{return Err(self.error("unterminated switch"));}
                self.statement(d+1)?;
            }
        }
        if alternative {self.expect(K::Semi)?;}
        // Fallthrough from the last body must not re-enter the default.
        let end=self.emit(I::Jump{target:0})?;
        self.patch(pending)?;
        if let Some(target)=default{self.emit(I::Jump{target})?;}
        self.patch(end)?;self.end_loop()?;
        if let Some(slot)=temp{self.emit(I::Clear{slot})?;}
        Ok(())
    }
    fn statement(&mut self,d:usize)->Result<(),CompileError>{
        let t=self.cur();
        self.statement_inner(d)?;
        if self.destructors && !self.method_body && !self.in_method &&
            matches!(t.k,K::Var(_)|K::New|K::Unset|K::Name(_)|K::Static|K::Lp|K::List|K::Ls){
            self.drain(false,t.pos)?;
        }
        Ok(())
    }
    fn statement_inner(&mut self,d:usize)->Result<(),CompileError>{
        self.depth(d)?;
        if let K::AliasConflict(name,interface,previous)=self.cur().k{
            let pos=self.take().pos;
            self.expect(K::Semi)?;
            let name=ByteString::from_bytes(name,self.limits.string_bytes).map_err(|_|err(pos,"alias length"))?;
            return self.emit_at(I::AliasConflict{name,interface,line:self.line(previous)},pos,0).map(|_|());
        }
        if self.linking && matches!(self.cur().k,K::Name(n) if n.eq_ignore_ascii_case(b"exit")||n.eq_ignore_ascii_case(b"die"))
            && self.ts.get(self.at+1).is_some_and(|t|t.k==K::Semi){
            self.take();self.take();let src=self.constant(Value::Int(0))?;
            self.emit(I::Terminate{src})?;return Ok(())
        }
        if self.linking && self.cur().k==K::Lb {return self.block(d+1)}
        if self.linking && self.static_statement(d)? {return Ok(())}
        if self.linking && self.global_statement()? {return Ok(())}
        if self.linking && self.branch()? {return Ok(())}
        let first = self.cur().k;
        let next = self.ts.get(self.at + 1).map(|token| token.k);
        let ends_after_next = self.ts.get(self.at + 2).is_some_and(|token| token.k == K::Semi);
        let expression = match first {
            K::Static if self.linking && self.in_method && next==Some(K::Scope)=>true,
            K::Var(_) => {
                let direct = self.assignment_ahead(self.at + 1)
                    || matches!(next, Some(K::Inc | K::Dec)) && ends_after_next;
                !direct || self.word_logic_ahead()
            },
            K::Inc | K::Dec => {
                let direct = matches!(next, Some(K::Var(_))) && ends_after_next;
                !direct || self.word_logic_ahead()
            },
            K::Name(_) | K::NameLiteral(_) | K::ConstantName(_, _) | K::Match
                | K::Array | K::List | K::Print | K::Throw | K::New | K::Ls | K::Lp | K::Num(_) | K::Str(_, _) | K::Interpolated(_, _, _)
                | K::True | K::False | K::Null | K::Not | K::Silence | K::Isset | K::Empty | K::Count
                | K::Cast(_) | K::BoolCast | K::Add | K::Sub | K::BitNot => true,
            _ => false,
        };
        if expression {
            self.discard_expression(d + 1)?;
            return self.expect(K::Semi);
        }
        let t=self.take();
        match t.k {
            K::Var(n)=>{
                let dst=self.variable(n)?;
                if self.eat(K::Ls){
                    let (parents,key)=self.write_path(d)?;
                    if let K::Update(op)=self.cur().k{
                        self.take();return self.compound_path_assignment(dst,None,parents,key,op,d);
                    }
                    let end=if self.eat(K::CoalesceAssign){
                        if key.is_none(){return Err(self.error("coalesce append unsupported"));}
                        Some(self.coalesce_guard(dst,None,&parents,key)?)
                    }else{self.expect(K::Assign)?;None};
                    if end.is_none() && self.eat(K::Amp){
                        let key=key.ok_or_else(||self.error("reference append unsupported"))?;
                        let from_table=self.php_diagnostics && matches!(self.cur().k,K::Var(_)) &&
                            self.ts.get(self.at+1).is_some_and(|t|t.k==K::Ls);
                        let src=if from_table {
                            let tmp=self.slot()?;
                            self.reference_source(tmp,d+1)?;
                            tmp
                        }else{self.named_slot()?};
                        self.expect(K::Semi)?;
                        match parents.as_slice(){
                            []=>{self.emit(I::ElementBind{array:dst,key,src})?;},
                            [parent]=>{self.emit(I::ElementPathBind{array:dst,parent:*parent,key,src})?;},
                            _=>return Err(self.error("nested reference destination depth unsupported")),
                        }
                        if from_table{self.emit(I::Clear{slot:src})?;}
                        return Ok(());
                    }
                    let start=self.code.len();let first=self.slots;let first_names=self.vars.len();let src=self.expr(0,d)?;self.nested_rhs(&parents,start,first,first_names)?;self.expect(K::Semi)?;
                    if let (None,Some(key))=(end,key){
                        self.emit(I::DimensionAssign{root:dst,property:None,parents,key,src,result:None})?;
                    }else{self.assignment_store(dst,None,parents,key,true,src,t.pos)?;}
                    if let Some(end)=end{self.patch(end)?;}
                }else if self.eat(K::Member){
                    let name=self.property_name()?;
                    if self.eat(K::Ls){
                        let (parents,key)=self.write_path(d)?;
                        if let K::Update(op)=self.cur().k{
                            self.take();if key.is_none(){return Err(self.error("compound assignment append unsupported"));}
                            return self.compound_path_assignment(dst,Some(name),parents,key,op,d);
                        }
                        let end=if self.eat(K::CoalesceAssign){
                            if key.is_none(){return Err(self.error("coalesce append unsupported"));}
                            Some(self.coalesce_guard(dst,Some(&name),&parents,key)?)
                        }else{self.expect(K::Assign)?;None};
                        let src=self.expr(0,d)?;self.expect(K::Semi)?;
                        if let (None,Some(key))=(end,key){
                            self.emit(I::DimensionAssign{root:dst,property:Some(name),parents,key,src,result:None})?;
                        }else{self.assignment_store(dst,Some(name),parents,key,true,src,t.pos)?;}
                        if let Some(end)=end{self.patch(end)?;}
                    }else if let K::Update(op)=self.cur().k{
                        self.take();return self.compound_path_assignment(dst,Some(name),Vec::new(),None,op,d);
                    }else if self.eat(K::CoalesceAssign){
                        let end=self.coalesce_guard(dst,Some(&name),&[],None)?;
                        let src=self.expr(0,d)?;self.expect(K::Semi)?;
                        self.emit(I::PropertySet{object:dst,name,src})?;self.patch(end)?;
                    }else{
                    self.expect(K::Assign)?;
                    if self.eat(K::Amp){
                        let src=self.slot()?;self.reference_source(src,d+1)?;self.expect(K::Semi)?;
                        self.emit(I::PropertyBind{object:dst,name,src})?;self.emit(I::Clear{slot:src})?;
                    }else{let src=self.expr(0,d)?;self.expect(K::Semi)?;self.emit(I::PropertySet{object:dst,name,src})?;}
                    }
                }else{
                    self.simple_assignment(dst,d,true)?;self.expect(K::Semi)?;
                }
            },
            K::Inc|K::Dec=>{
                let dst=self.named_slot()?;
                self.expect(K::Semi)?;
                self.increment(dst,t.k)?;
            },
            K::InlineText(bytes) => {
                let value = ByteString::from_bytes(bytes, self.limits.string_bytes)
                    .map_err(|_| err(t.pos, "inline text allocation or string limit"))?;
                let src = self.constant(Value::Bytes(value))?;
                self.emit(I::Emit { src })?;
            },
            K::Echo=>{loop{let src=self.expr(0,d)?;self.emit(I::Emit{src})?;if !self.eat(K::Comma){break;}}self.expect(K::Semi)?;},
            K::Return => {
                let has_value = self.cur().k != K::Semi;
                let callable: &[u8] = if self.method_body { b"method" } else { b"function" };
                if let Some(contract) = &self.return_type {
                    if return_types::is_builtin(contract, Builtin::Never) {
                        return Err(self.declaration_error(t.pos, false, &[b"A never-returning ", callable, b" must not return"]));
                    }
                    if !has_value && !return_types::is_builtin(contract, Builtin::Void) {
                        let hint = if return_types::accepts_null(contract) {
                            b" (did you mean \"return null;\" instead of \"return;\"?)".as_slice()
                        } else { b"" };
                        return Err(self.declaration_error(t.pos, false, &[b"A ", callable, b" with return type must return a value", hint]));
                    }
                }
                let before = self.code.len();
                let src = if has_value { Some(self.expr(0,d)?) } else { None };
                self.expect(K::Semi)?;
                if has_value && self.return_type.as_ref().is_some_and(|contract| return_types::is_builtin(contract, Builtin::Void)) {
                    let literal_null = matches!(&self.code[before..], [I::Const { value: Value::Null, .. }]);
                    let hint = if literal_null {
                        b" (did you mean \"return;\" instead of \"return null;\"?)".as_slice()
                    } else { b"" };
                    return Err(self.declaration_error(t.pos, false, &[b"A void ", callable, b" must not return a value", hint]));
                }
                self.emit_return(src, t.pos)?;
            },
            K::While=>{let start=self.code.len();let src=self.condition(d)?;let j=self.emit(I::JumpIfFalse{src,target:0})?;self.begin_loop(start,None)?;self.loop_body(d+1,K::EndWhile)?;self.emit(I::Jump{target:start})?;self.patch(j)?;self.end_loop()?;},
            K::Do=>{
                // Jump over the continue trampoline on first entry. A continue
                // goes to the condition, never directly back into the body.
                let enter=self.emit(I::Jump{target:0})?;
                let trampoline=self.emit(I::Jump{target:0})?;
                self.patch(enter)?;let body=self.code.len();
                self.begin_loop(trampoline,None)?;self.control_body(d+1)?;
                self.expect(K::While)?;self.patch(trampoline)?;
                let src=self.condition(d)?;self.expect(K::Semi)?;
                let end=self.emit(I::JumpIfFalse{src,target:0})?;
                self.emit(I::Jump{target:body})?;self.patch(end)?;self.end_loop()?;
            },
            K::For=>{
                self.expect(K::Lp)?;
                if self.cur().k!=K::Semi {self.for_effects(d)?;}self.expect(K::Semi)?;
                let head=self.code.len();
                let cond=if self.cur().k==K::Semi {self.constant(Value::Bool(true))?}else{
                    loop {
                        let first_pc = self.code.len();
                        let first_slot = self.slots;
                        let src = self.expr(0, d + 1)?;
                        if !self.eat(K::Comma) { break src; }
                        self.discard_result(src, first_pc, first_slot)?;
                    }
                };
                self.expect(K::Semi)?;
                let end=self.emit(I::JumpIfFalse{src:cond,target:0})?;
                let body=self.emit(I::Jump{target:0})?;
                let update=self.code.len();
                if self.cur().k!=K::Rp {self.for_effects(d)?;}self.expect(K::Rp)?;
                self.emit(I::Jump{target:head})?;self.patch(body)?;
                self.begin_loop(update,None)?;self.loop_body(d+1,K::EndFor)?;self.emit(I::Jump{target:update})?;
                self.patch(end)?;self.end_loop()?;
            },
            K::Foreach=>{
                self.expect(K::Lp)?;
                let source_position = self.cur().pos;
                let literal_root=self.php_diagnostics && matches!(self.cur().k,K::Ls|K::Array);
                let named_root=matches!(self.cur().k,K::Var(_))&&self.ts.get(self.at+1).is_some_and(|t|t.k==K::As);
                let src=self.expr(0,d+1)?;self.expect(K::As)?;
                if self.foreach_destructure_ahead() {
                    return self.foreach_destructure(src, source_position, d);
                }
                let first_ref=self.eat(K::Amp);let first=self.named_slot()?;
                let (key,value,by_ref)=if self.eat(K::Arrow){
                    if first_ref{return Err(self.error("foreach key reference unsupported"));}
                    let by_ref=self.eat(K::Amp);(Some(first),self.named_slot()?,by_ref)
                }else{(None,first,first_ref)};
                self.expect(K::Rp)?;
                if by_ref{
                    let named_root=named_root || (literal_root && self.code.iter().any(|op|matches!(op,I::ArrayNew{dst} if *dst==src)));
                    if !named_root||src==value||key.is_some_and(|k|k==src||k==value){return Err(self.error("foreach reference requires distinct named root and destinations"));}
                    let cursor=self.slot()?;
                    self.emit(I::ForeachRefStart{array:src,cursor})?;
                    let head=self.code.len();let next=self.emit(I::ForeachRefNext{array:src,cursor,key,value,end:0})?;
                    // Only local exits and return are admitted by the region verifier.
                    // There is no iterator table owner to transfer or clear.
                    self.begin_loop(head,None)?;self.loop_body(d+1,K::EndForeach)?;
                    if self.php_diagnostics {
                        // Bind edits to this iterator, never to a by-value snapshot.
                        for op in &mut self.code[head+1..] {
                            let edit=match op {
                                I::ArraySet{array,key,src:v} if *array==src=>execution::LiveEdit::Set(*key,*v),
                                I::DimensionAssign{root,property:None,parents,key,src:v,result:None}
                                    if *root==src && parents.is_empty()=>execution::LiveEdit::Set(Some(*key),*v),
                                I::ArrayUnset{array,key} if *array==src=>execution::LiveEdit::Remove(*key),
                                I::Copy{dst,src:v} if *v==src && self.vars.iter().any(|(_,n)|n==dst)=>execution::LiveEdit::Snapshot(*dst),
                                _=>continue
                            };
                            *op=I::LiveEdit{array:src,cursor,edit};
                        }
                    }
                    self.emit(I::Jump{target:head})?;
                    self.patch(next)?;self.end_loop()?;self.emit(I::ForeachRefEnd{cursor})?;
                }else if self.closed_foreach{
                    if !named_root||src==value||key.is_some_and(|k|k==src||k==value){return Err(self.error("closed foreach value requires distinct named root and destinations"));}
                    let snapshot=self.slot()?;let cursor=self.slot()?;
                    self.emit(I::ForeachValueStart{array:src,snapshot,cursor})?;
                    let head=self.code.len();let next=self.emit(I::ForeachValueNext{snapshot,cursor,key,value,end:0})?;
                    self.begin_loop(head,None)?;self.loop_body(d+1,K::EndForeach)?;self.emit(I::Jump{target:head})?;
                    self.patch(next)?;self.end_loop()?;self.emit(I::ForeachValueEnd{snapshot,cursor})?;
                }else{
                    let snapshot=self.slot()?;self.emit_at(I::Copy{dst:snapshot,src}, source_position, 0)?;
                    let cursor=self.constant(Value::Int(0))?;
                    let head=self.code.len();let next=self.emit_at(I::ForeachNext{snapshot,cursor,key,value,end:0}, source_position, 0)?;
                    self.begin_loop(head,Some((snapshot,cursor)))?;self.loop_body(d+1,K::EndForeach)?;self.emit(I::Jump{target:head})?;
                    self.patch(next)?;self.end_loop()?;
                    self.emit(I::Clear{slot:snapshot})?;self.emit(I::Clear{slot:cursor})?;
                }
            },
            K::Unset=>{
                self.expect(K::Lp)?;
                loop {
                    let array=self.named_slot()?;
                    if self.immutable_this(array) && !matches!(self.cur().k, K::Ls | K::Member) {
                        return Err(self.error("cannot unset this"));
                    }
                    if self.eat(K::Ls){
                        let keys=self.unset_keys(d)?;
                        if keys.len()==1 {self.emit(I::ArrayUnset{array,key:keys[0]})?;}
                        else {self.emit(I::ArrayPathUnset{array,keys})?;}
                    }
                    else if self.eat(K::Member){
                        let name=self.property_name()?;
                        if self.eat(K::Ls){let keys=self.unset_keys(d)?;self.emit(I::PropertyArrayUnset{object:array,name,keys})?;}
                        else{self.emit(I::PropertyUnset{object:array,name})?;}
                    }
                    else {self.emit(I::Clear{slot:array})?;}
                    if !self.eat(K::Comma){break;}
                    if self.cur().k==K::Rp{break;}
                }
                self.expect(K::Rp)?;self.expect(K::Semi)?;
            },
            K::Break|K::Continue=>{
                if self.loops.is_empty(){return Err(err(t.pos,"loop control outside loop"));}
                let level=if self.cur().k==K::Semi {1}else{
                    let paren=self.eat(K::Lp);
                    let n=self.take();
                    let K::Num(raw)=n.k else{return Err(err(n.pos,"expected positive literal loop level"));};
                    if raw.first()==Some(&b'0') || !raw.iter().all(u8::is_ascii_digit){return Err(err(t.pos,"loop level must be positive decimal literal"));}
                    let n=std::str::from_utf8(raw).ok().and_then(|v|v.parse::<usize>().ok()).filter(|&v|v>0).ok_or_else(||err(t.pos,"invalid loop level"))?;
                    if paren{self.expect(K::Rp)?;}
                    n
                };
                self.expect(K::Semi)?;
                let index=self.loops.len().checked_sub(level).ok_or_else(||err(t.pos,"loop level exceeds nesting"))?;
                if t.k==K::Continue && self.loops[index].is_switch{return Err(err(t.pos,"continue targeting switch requires diagnostics"));}
                if self.loops[index].finally_depth != self.finally_depth {
                    return Err(err(t.pos, "jump out of a finally block is disallowed"));
                }
                let through_finally = self.loops[index].protected_depth != self.protected_depth;
                // Cleanup of bypassed iterations must wait for the actual
                // jump: a finally may replace it with a throw or return.
                let mut deferred = Vec::new();
                for inner in ((index+1)..self.loops.len()).rev() {
                    let (snapshot, cursor) = self.loops[inner].cleanup.map_or((None, None), |(s,c)| (Some(s), Some(c)));
                    for slot in [snapshot, cursor, self.loops[inner].switch_temp].into_iter().flatten() {
                        if through_finally {
                            crate::memory::reserve(&mut deferred, 1, self.limits.slots)
                                .map_err(|_| err(t.pos, "loop cleanup capacity"))?;
                            deferred.push(slot);
                        } else {
                            self.emit(I::Clear { slot })?;
                        }
                    }
                }
                let target = if t.k == K::Continue { self.loops[index].head } else { 0 };
                let jump = if through_finally {
                    deferred.sort_unstable();
                    I::Leave { target, cleanup: deferred }
                } else {
                    I::Jump { target }
                };
                let j = self.emit(jump)?;
                if t.k==K::Break {
                    let limit=self.limits.instructions;
                    let ctx=self.loops.get_mut(index).ok_or_else(||err(t.pos,"loop context"))?;
                    crate::memory::reserve(&mut ctx.breaks,1,limit).map_err(|_|err(t.pos,"break capacity"))?;ctx.breaks.push(j);
                }
            },
            K::Try => self.try_statement(d + 1)?,
            K::Switch=>{self.switch_statement(d+1)?;},
            K::If=>{self.if_chain(d,true)?;},
            K::Semi=>{},_=>return Err(err(t.pos,"unsupported statement")),
        } Ok(())
    }
}
pub fn compile(source: &[u8], limits: Limits) -> Result<Program, CompileError> {
    compile_inner(source, None, limits, false, false, false, &mut None, &mut Vec::new())
}

pub fn compile_with_php_diagnostics(source: &[u8], limits: Limits) -> Result<Program, CompileError> {
    compile_inner(source, None, limits, false, false, true, &mut None, &mut Vec::new())
}

pub fn compile_source_with_diagnostics(source: &[u8], limits: Limits) -> Result<Program, SourceError> {
    compile_source(source, None, limits, true)
}

/// Compile a file using its resolved path as the origin of source constants.
pub fn compile_file(
    source: &[u8], path: &Path, limits: Limits, php_diagnostics: bool,
) -> Result<Program, SourceError> {
    compile_source(source, Some(path), limits, php_diagnostics)
}

type Notices = Vec<(usize, &'static [u8])>;
fn compile_source(
    source: &[u8], path: Option<&Path>, limits: Limits, php_diagnostics: bool,
) -> Result<Program, SourceError> {
    let mut declaration = None;
    let mut notices=Vec::new();
    compile_inner(source, path, limits, false, false, php_diagnostics, &mut declaration,&mut notices).map_err(|mut error| {
        if php_diagnostics && declaration.is_none() {
            if let Some((offset, diagnostic)) = diagnostics::inspect_file(source, &error,path) {
                error.offset=offset;
                declaration=Some(diagnostic);
            }
        }
        SourceError {
        prior_deprecations:{ notices.retain(|(pos,_)| *pos<error.offset); notices },
        offset: error.offset, message: error.message, declaration,
        }
    })
}

fn diagnostic_variables(variables: &[(&[u8], usize)], pos: usize) -> Result<Vec<(usize, ByteString)>, CompileError> {
    let mut names = Vec::new();
    names.try_reserve_exact(variables.len()).map_err(|_| err(pos, "diagnostic variable reservation"))?;
    for &(name, slot) in variables {
        names.push((slot, ByteString::from_bytes(name, SOURCE_LIMIT).map_err(|_| err(pos, "diagnostic variable name"))?));
    }
    names.sort_unstable_by_key(|entry| entry.0);
    Ok(names)
}

fn compile_inner(source:&[u8],source_path:Option<&Path>,limits:Limits,nested_paths:bool,closed_foreach:bool,php_diagnostics:bool,
                 declaration: &mut Option<DeclarationDiagnostic>, notices:&mut Notices)->Result<Program,CompileError>{
    let result=compile_pass(source,source_path,limits,nested_paths,closed_foreach,php_diagnostics,declaration,notices,false);
    let Err(ref error)=result else{return result};
    if declaration.is_some() || source.len()>32768 || !matches!(error.message,
        "static method must have a concrete body"|"scoped constructor call unsupported"|"catch variable outside closed scalar method domain"|"static or abstract constructor unsupported"|"unsupported token"|"method receiver outside immutable this domain"|"unsupported keyword"|"invalid property declaration modifiers"|"expected method parameter"|
        "unknown static instance method"|"expected untyped public property"|"expected supported expression"|"unexpected token"|"unknown function"|
        "special variable unsupported"|"unsupported variable name"|"expected user class name"|"magic method unsupported"|"interface must be declared before use"|"parent must be a preceding user class"|
        "default must be a supported scalar constant expression"|"static expression not supported"|"static properties unsupported"|"expected static property name"|"unknown explicit static class"|"unsupported statement"|"expected function name"|"expected method name"|"expected method parameters"|"expected variable"|"unknown static method"|"unsupported argument count"|"unknown class"|"qualified construction unsupported"|"Throwable construction outside closed scalar method domain") {
        return result;
    }
    // A PHP diagnostic takes precedence over any extended grammar. Speculative
    // lowering owns its own notices and never publishes a partially linked unit.
    if diagnostics::inspect(source,error).is_some(){return result}
    let mut next=Vec::new();
    let mut linked_diagnostic=None;
    match compile_pass(source,source_path,limits,false,false,php_diagnostics,&mut linked_diagnostic,&mut next,true){
        Ok(program)=>{*notices=next;Ok(program)}
        // A resolved override uses the original function token and the
        // parent method contract. No speculative notices escape on failure.
        Err(e) if (e.message=="final method override" || e.message=="missing override target" && php_diagnostics) && linked_diagnostic.is_some()=>{
            *declaration=linked_diagnostic;Err(e)
        }
        Err(_)=>result
    }
}
fn compile_pass(source:&[u8],source_path:Option<&Path>,limits:Limits,nested_paths:bool,closed_foreach:bool,php_diagnostics:bool,
                 declaration: &mut Option<DeclarationDiagnostic>, notices:&mut Notices,linking:bool)->Result<Program,CompileError>{
    notices.clear();
    let (mut original,doc_specs)=if linking{lex_mode(source,false,true)?}else{lex(source)?};
    let mut halt=None;
    if linking && original.len()>=5 {
        let n=original.len()-5;
        if matches!(original[n].k,K::Name(name) if name.eq_ignore_ascii_case(b"__halt_compiler"))
            && original[n+1].k==K::Lp && original[n+2].k==K::Rp && original[n+3].k==K::Semi {
            halt=Some(original[n+4].pos);
            original.drain(n..n+4);
        }
    }
    if source_path.is_some() && source.starts_with(b"#!") {
        if let Some(Token{k:K::InlineText(text),..})=original.first_mut(){
            let skip=text.iter().position(|b|*b==b'\n').map_or(text.len(),|i|i+1);
            *text=&text[skip..];
            if text.is_empty(){original.remove(0);}
        }
    }
    let documents=document::prepare_all(&doc_specs)?;
    let raw=if documents.is_empty() { original } else {
        let mut lowered=Vec::new();
        lowered.try_reserve_exact(original.len()).map_err(|_| err(0, "document token reservation"))?;
        for t in original {
            let k=if let K::Document(index)=t.k {
                documents.get(index).ok_or_else(|| err(t.pos,"document lowering mismatch"))?.kind()
            } else { t.k };
            lowered.push(Token{k,pos:t.pos});
        }
        lowered
    };
    // PHP accepts reserved words as named-argument labels. Normalize only
    // keyword + colon in argument position before declaration pre-scans;
    // otherwise `class:` would look like a class declaration to classes::plans.
    // Keep original source spelling: named parameter labels are case-sensitive.
    let mut hook_names=Vec::new();
    let mut enum_types=Vec::new();
    let mut attributes=link::attributes::Attributes::default();
    let mut generator_types=Vec::new();
    let mut anonymous=Vec::new();
    let mut strict_types=false;
    let mut internal_class=false;
    let mut deferred_traits=false;
    let mut namespaced_link=false;
    let mut raw=if linking {
        let mut raw=raw;
        if let [Token{k:K::Name(keyword),..},Token{k:K::Lp,..},Token{k:K::Name(option),..},Token{k:K::Assign,..},Token{k:K::Num(level),..},Token{k:K::Rp,..},Token{k:K::Semi,..},..]=raw.as_slice(){
            if keyword.eq_ignore_ascii_case(b"declare") && option.eq_ignore_ascii_case(b"strict_types") && matches!(*level,b"0"|b"1"){
                strict_types=*level==b"1";
                raw.drain(..7);
            }
        }
        let raw=attributes.collect(raw,source,strict_types)?;
        let no_classes=!raw.iter().any(|t|t.k==K::Class);
        let raw=if php_diagnostics {link::globals::arrows(raw)?} else {raw};
        let raw=link::modules(raw,&mut generator_types,&mut anonymous)?;
        internal_class=no_classes && raw.windows(2).any(|w|w[0].k==K::Class && matches!(w[1].k,K::Name(b"Fiber"|b"Deprecated")));
        let raw=link::enums(raw,&mut enum_types,source)?;
        namespaced_link=raw.iter().any(|t|t.k==K::Namespace);
        deferred_traits=namespaced_link && raw.iter().any(|t|matches!(t.k,K::Name(n) if n.eq_ignore_ascii_case(b"trait")));
        if deferred_traits {raw} else {link::prepare(raw,source,&mut hook_names,php_diagnostics)?}
    }else{raw};
    for i in 1..raw.len().saturating_sub(1) {
        if !matches!(raw[i - 1].k, K::Lp | K::Comma) || raw[i + 1].k != K::Colon {
            continue;
        }
        let width = match raw[i].k {
            K::Class => 5,
            K::Interface => 9,
            K::Function => 8,
            // PHP reserves `array` as a constructor keyword, but `array:`
            // is also the exact (case-sensitive) name of native parameters.
            // Preserve the source spelling; only keyword + colon in a call
            // argument position is converted to a named-argument token.
            K::Array => 5,
            _ => continue,
        };
        let pos = raw[i].pos;
        let spelling = source.get(pos..pos + width)
            .ok_or_else(|| err(pos, "named argument label boundary"))?;
        raw[i].k = K::Name(spelling);
    }
    let names=if namespaces::needs_plan(&raw) { Some(namespaces::plan(source, &raw, php_diagnostics, declaration, deferred_traits)?) } else { None };
    let ts=if let Some(names)=&names {
        let mut normalized=Vec::new();
        normalized.try_reserve_exact(names.len()).map_err(|_| err(0, "token capacity"))?;
        normalized.extend(names.iter().map(|name| name.token()));
        normalized
    } else { raw };
    let ts=if namespaced_link {link::normalized_registry(ts)?}else{ts};
    let ts=if deferred_traits {link::prepare(ts,source,&mut hook_names,php_diagnostics)?}else{ts};
    let mut global_returns=Vec::new();
    let ts=if linking && php_diagnostics{link::globals::plan(ts,&mut global_returns)?}else{ts};
    let ts=if linking && php_diagnostics{link::late_defaults(ts)?}else{ts};
    let mut class_plans=classes::plans(&ts,linking,php_diagnostics,declaration,notices)?;
    for plan in &mut class_plans {plan.dynamic=attributes.dynamic.contains(&ts[plan.declaration].pos);}
    attributes.validate(&ts,&class_plans,&anonymous,declaration)?;
    let signatures=signatures(&ts, &class_plans)?;
    let typed_properties=ts.iter().enumerate().any(|(i,t)|(matches!(t.k,K::Public|K::Private|K::Protected|K::Readonly) || (t.k==K::Rp && i>=3 && matches!(ts[i-3].k,K::Public|K::Private|K::Protected))) && parameters::property_prefix(&ts,i+1).is_some_and(|(_,next)|matches!(ts.get(next).map(|t|t.k),Some(K::Var(_)))));
    let mut line_breaks = Vec::new();
    for (i, &byte) in source.iter().enumerate() {
        if byte == b'\n' || (byte == b'\r' && source.get(i + 1) != Some(&b'\n')) {
            crate::memory::reserve(&mut line_breaks, 1, SOURCE_LIMIT).map_err(|_|err(i,"source line capacity"))?;
            line_breaks.push(i + 1);
        }
    }
    let has_word_logic=ts.iter().any(|t|matches!(t.k,K::WordAnd|K::WordOr|K::WordXor));
    let mut p=Parser{class_defaults:false,attributes,request:None,destructors:false,handlers:None,static_roots:Vec::new(),global_returns,global_names:Vec::new(),labels:Default::default(),linking,named_callable:None,closure_lines:Vec::new(),closure_type_scope:None,default_work:constant_expression::WORK_LIMIT,destructure_work:destructure::SCAN_WORK, declaration:None,source,source_path,return_type:None,php_diagnostics,sites:Vec::new(),line_breaks,protected_depth:0,finally_depth:0,signatures,ts,at:0,arrow_capture:None,vars:Vec::new(),code:Vec::new(),slots:0,limits,loops:Vec::new(),symbols:Vec::new(),emitted:0,has_word_logic,nested_paths,closed_foreach,class_plans,classes:Vec::new(),in_method:false,method_body:false,closure_this:false,optional_receiver:false,class_metadata_left:execution::CLASS_METADATA_LIMIT,type_infos:Vec::new(),lexical_class:None,typed_properties};
    if linking {p.plan_globals()?;p.plan_statics()?;p.plan_request()?;}
    if linking && p.ts.windows(2).any(|pair|pair[1].k==K::Lp && matches!(pair[0].k,K::Name(n) if
        [b"set_error_handler".as_slice(), b"restore_error_handler", b"trigger_error", b"user_error"].iter().any(|s|n.eq_ignore_ascii_case(s)))) {
        p.handlers=Some(p.slots);
        for _ in 0..execution::handlers::MAX {p.slot()?;}
    }
    if let Some(offset)=halt {
        let name=ByteString::from_bytes(b"__COMPILER_HALT_OFFSET__",p.limits.string_bytes).map_err(|_|err(offset,"halt name capacity"))?;
        let src=p.constant(Value::Int(offset as i64))?;
        p.emit_at(I::DeclareGlobalConstant{name,src},offset,0)?;
        p.emit(I::Clear{slot:src})?;
    }
    if let Err(error)=method_contracts::link(&mut p) {
        *declaration=p.declaration.take();
        return Err(error);
    }
    while p.cur().k != K::Eof {
        let result = match p.cur().k {
            K::Function => p.declaration(),
            K::Class | K::Interface | K::Abstract | K::Final | K::Readonly => p.class_declaration(),
            K::NamespaceBoundary => { p.take(); Ok(()) },
            K::ConstKeyword => p.global_constant_declaration(),
            _ => p.statement(0),
        };
        if let Err(error) = result {
            *declaration = p.declaration.take();
            return Err(error);
        }
    }
    p.resolve_labels()?;
    if p.classes.len()!=p.class_plans.len(){return Err(p.error("class predeclaration mismatch"));}
    // Included files without an explicit return yield integer 1; CLI ignores return value.
    let src=p.constant(Value::Int(1))?;p.emit(I::Return{src})?;
    let pos=p.cur().pos;
    p.epilogue(pos)?;
    temporary_lifetime::lower_all(&mut p.code,p.slots,&p.vars,p.limits.instructions-p.emitted,pos,&mut p.sites)?;
    let mut functions=Vec::new(); functions.try_reserve_exact(p.symbols.len()).map_err(|_|err(pos,"function reservation"))?;
    let mut function_variables=Vec::new();function_variables.try_reserve_exact(p.symbols.len()).map_err(|_|err(pos,"function variables reservation"))?;
    let mut variadic_functions=[false;MAX_FUNCTIONS];
    let mut bodies=Vec::new();
    bodies.try_reserve_exact(p.symbols.len()).map_err(|_|err(pos,"trace body reservation"))?;
    let mut class_names=Vec::new();
    class_names.try_reserve_exact(p.class_plans.len()).map_err(|_|err(pos,"trace class reservation"))?;
    let mut deprecations = Vec::new();
    crate::memory::reserve(&mut deprecations,notices.len(),execution::MAX_CLASSES).map_err(|_|err(pos,"declaration diagnostic capacity"))?;
    for &(offset,message) in notices.iter() { deprecations.push((p.line(offset),message)); }
    let mut generators=Vec::new();
    let mut anonymous_classes=Vec::new();
    for (idx,class) in p.class_plans.iter().enumerate() {
        let label=if let Some((_,function))=generator_types.iter().find(|(id,_)|*id==class.name){
            crate::memory::reserve(&mut generators,1,8).map_err(|_|err(pos,"generator metadata"))?;
            // Lowering preserves the function's source position on the state class.
            // Match its declaring method, including inherited and static methods.
            let origin=p.ts[class.declaration].pos;
            let owner=p.class_plans.iter().find(|c|!generator_types.iter().any(|(id,_)|*id==c.name)
                && c.methods.iter().any(|m|p.ts[m.declaration].pos==origin && m.name.eq_ignore_ascii_case(function)));
            let label=if let Some(owner)=owner {
                ByteString::from_slices(&[owner.name,b"::",function],limits.string_bytes,limits.string_bytes)
            }else{ByteString::from_bytes(function,limits.string_bytes)};
            generators.push((idx,label.map_err(|_|err(pos,"generator name"))?));
            b"Generator".as_slice()
        }else if anonymous.contains(&class.name){
            crate::memory::reserve(&mut anonymous_classes,1,8).map_err(|_|err(pos,"anonymous metadata"))?;
            anonymous_classes.push((idx,p.line(p.ts[class.declaration].pos)));
            // PHP uses the first directly named interface, not the first
            // ancestor in the transitive interface mask.
            let header=&p.ts[class.declaration..class.opening];
            let first=header.windows(2).find_map(|pair|match (pair[0].k,pair[1].k){
                (K::Implements,K::Name(n))=>Some(n),_=>None,
            });
            let base=class.parent.and_then(|i|p.class_plans.get(i)).map(|c|c.name).or(first).unwrap_or(b"class");
            class_names.push(ByteString::from_slices(&[base,b"@anonymous"],limits.string_bytes,limits.string_bytes).map_err(|_|err(pos,"anonymous name"))?);
            continue;
        }else {class.name};
        class_names.push(ByteString::from_bytes(label, limits.string_bytes).map_err(|_|err(pos,"trace class name"))?);
    }
    // Preserve declaration order, including abstract methods with no executable body.
    if p.ts.iter().any(|t| matches!(t.k,K::Name(n) if n.eq_ignore_ascii_case(b"get_class_methods"))){
        for i in 0..p.type_infos.len(){
            for method in &p.class_plans[i].methods{
                let name=ByteString::from_bytes(method.name,execution::MAX_CLASS_NAME).map_err(|_|err(pos,"method name limit"))?;
                p.class_metadata_left=p.class_metadata_left.checked_sub(32+name.len()).ok_or_else(||err(pos,"method metadata limit"))?;
                let list=&mut p.type_infos[i].declared;
                crate::memory::reserve(list,1,execution::MAX_CLASS_METHODS).map_err(|_|err(pos,"method list limit"))?;
                list.push((name,method.visibility));
            }
        }
    }
    let mut method_visibility=Vec::new();
    method_visibility.try_reserve_exact(p.symbols.len()).map_err(|_|err(pos,"method visibility capacity"))?;
    let mut method_prototypes=Vec::new();
    method_prototypes.try_reserve_exact(p.symbols.len()).map_err(|_|err(pos,"method prototype capacity"))?;
    p.class_metadata(p.symbols.len().checked_mul(std::mem::size_of::<Option<usize>>()).ok_or_else(||err(pos,"method prototype metadata limit"))?)?;
    // Account for callable parameter-name metadata before moving the symbol
    // table. After `into_iter` the parser is partially moved, so its budget
    // method cannot be borrowed again. This bound covers all linked formals.
    let callable_formal_work = p.symbols.iter().try_fold(0usize, |total, symbol| {
        let function = symbol.function.as_ref().ok_or_else(||err(pos,"unknown callable"))?;
        let mut bytes = total;
        for slot in 0..function.params {
            let name = symbol.variables.iter().find(|(_, index)| *index == slot)
                .map(|(name, _)| *name).ok_or_else(||err(pos,"missing callable parameter"))?;
            bytes = bytes.checked_add(name.len())
                .and_then(|n|n.checked_add(std::mem::size_of::<ByteString>()))
                .ok_or_else(||err(pos,"callable formal metadata overflow"))?;
        }
        Ok::<usize,CompileError>(bytes)
    })?;
    p.class_metadata(callable_formal_work)?;
    for (id,symbol) in p.symbols.into_iter().enumerate() {
        variadic_functions[id]=symbol.closure_variadic || (symbol.class.is_none()&&p.signatures.iter().any(|sig|sig.variadic&&sig.name.eq_ignore_ascii_case(symbol.name)));
        let function = symbol.function.ok_or_else(||err(pos,"unknown function"))?;
        let name = ByteString::from_bytes(symbol.source_name, SOURCE_LIMIT).map_err(|_|err(pos,"trace function name"))?;
        let is_static = symbol.class.is_some_and(|class| {
            p.class_plans[class].methods.iter().any(|method| method.is_static && method.name.eq_ignore_ascii_case(symbol.name))
        });
        let visibility=symbol.class.and_then(|class|p.class_plans[class].methods.iter().find(|m|m.name.eq_ignore_ascii_case(symbol.name))).map_or(execution::class_authority::Visibility::Public,|m|m.visibility);
        method_visibility.push(visibility);
        method_prototypes.push(symbol.class.and_then(|class|p.class_plans[class].methods.iter().find(|m|m.name.eq_ignore_ascii_case(symbol.name))).map(|m|m.prototype_owner));
        // The dynamic-call ABI requires formal names even when diagnostics are disabled.
        // Parameter slots are allocated first, before local temporaries, and their
        // spelling is case-sensitive. Do not alias diagnostics metadata for execution.
        let mut parameter_names = Vec::new();
        parameter_names.try_reserve_exact(function.params)
            .map_err(|_|err(pos,"callable formal-name reservation"))?;
        for slot in 0..function.params {
            let name = symbol.variables.iter().find(|(_, index)| *index == slot)
                .map(|(name, _)| *name).ok_or_else(||err(pos,"missing formal parameter name"))?;
            parameter_names.push(ByteString::from_bytes(name, SOURCE_LIMIT)
                .map_err(|_|err(pos,"callable formal-name capacity"))?);
        }
        let variables = if php_diagnostics || symbol.closure_identity.is_some() || p.handlers.is_some() { diagnostic_variables(&symbol.variables, pos)? } else { Vec::new() };
        bodies.push(Body { declaration_line:symbol.declaration_line,closure_identity: symbol.closure_identity, parameter_names, parameter_defaults: symbol.parameter_defaults, return_type: symbol.return_type, name, class: symbol.class, is_static, sites: symbol.sites, variadic: variadic_functions[id], params: function.params, variables });
        functions.push(function);
        function_variables.push(symbol.variables);
    }
    for code in std::iter::once(p.code.as_slice()).chain(functions.iter().map(|f|f.code.as_slice())) {
        for i in code {if let I::Call{function,args,..}|I::MethodCall{function,args,..}=i {
            if functions.get(*function).is_none_or(|f|f.params!=args.len()){return Err(err(pos,"unsupported argument count"));}
        }}
    }
    let mut parents = Vec::new();
    if p.class_plans.iter().any(|plan| plan.parent.is_some()) {
        crate::memory::reserve(&mut parents, p.class_plans.len(), execution::MAX_CLASSES)
            .map_err(|_| err(pos, "class ancestry capacity"))?;
        parents.extend(p.class_plans.iter().map(|plan| plan.parent));
    }
    if !p.classes.is_empty(){
        execution::classes::validate_classes(&p.code, &functions, &p.classes, &parents, limits,true)
            .map_err(|_|err(pos,"class metadata or method domain invalid"))?;
    }
    // Reparse only for closed domains. Discover both flags together so a
    // module requiring both atomic path reads and value traversal normally
    // needs one reparse; each flag is monotone and can change only once.
    let element_domain=std::iter::once(p.code.as_slice()).chain(functions.iter().map(|f|f.code.as_slice())).any(|code|code.iter().any(|i|matches!(i,I::ElementAlias{..}|I::ElementBind{..}|I::ElementPathAlias{..}|I::ElementPathBind{..}|I::ElementPathGet{..}|I::ForeachRefStart{..}|I::ForeachRefNext{..}|I::ForeachRefEnd{..}|I::ForeachValueStart{..}|I::ForeachValueNext{..}|I::ForeachValueEnd{..})));
    let want_nested=nested_paths||execution::element_alias::has_nested_paths(&p.code,&functions);
    let want_closed=closed_foreach||(element_domain&&std::iter::once(p.code.as_slice()).chain(functions.iter().map(|f|f.code.as_slice())).any(|code|code.iter().any(|i|matches!(i,I::ForeachNext{..}))));
    if want_nested!=nested_paths||want_closed!=closed_foreach{return compile_pass(source,source_path,limits,want_nested,want_closed,php_diagnostics,declaration,notices,linking);}
    if element_domain {
        if !p.classes.is_empty(){return Err(err(pos,"classes outside closed element reference domain"));}
        if std::iter::once(p.code.as_slice()).chain(functions.iter().map(|f|f.code.as_slice())).any(|code|code.iter().any(|i|matches!(i,I::Call{function,..} if variadic_functions[*function]))) {
            return Err(err(pos,"variadic element reference domain unsupported"));
        }
        let mut analysis_work=execution::element_alias::MAX_ANALYSIS_WORK;
        let table_returns=execution::element_alias::validate_module_domain(&p.code,p.slots,Some(&p.vars),&functions,Some(&function_variables),true,&mut analysis_work)
            .map_err(|_|err(pos,if nested_paths{"element reference domain: bounded flat/two-dimensional tables, scalar element cells, bounded CFG and monomorphic calls/returns"}else{"element reference domain: flat scalar arrays, disjoint scalar/table references, bounded CFG and monomorphic calls/returns"}))?;
        if table_returns.contains(&true){
            // Charge mandatory ownership lowering to the same module-wide
            // instruction limit as all earlier compiler passes.
            let total=functions.iter().try_fold(p.code.len(),|n,f|n.checked_add(f.code.len())).ok_or_else(||err(pos,"return instruction limit"))?;
            let mut remaining=p.limits.instructions.checked_sub(total).ok_or_else(||err(pos,"return instruction limit"))?;
            let extra=temporary_lifetime::lower_return_calls(&mut p.code,p.slots,&p.vars,&table_returns,remaining,pos,&mut p.sites)?;
            remaining-=extra;
            for ((f,names),body) in functions.iter_mut().zip(&function_variables).zip(&mut bodies){
                let extra=temporary_lifetime::lower_return_calls(&mut f.code,f.slots,names,&table_returns,remaining,pos,&mut body.sites)?;
                remaining-=extra;
            }
            // Revalidate the lowered CFG without provisional Call copies and
            // without resetting the compiler's abstract-analysis budget.
            let final_returns=execution::element_alias::validate_module_domain(&p.code,p.slots,Some(&p.vars),&functions,Some(&function_variables),false,&mut analysis_work)
                .map_err(|_|err(pos,"table return ownership verification"))?;
            if final_returns!=table_returns{return Err(err(pos,"return shape changed during lowering"));}
        }
    }
    let variables = if php_diagnostics || p.handlers.is_some() { diagnostic_variables(&p.vars, pos)? } else { Vec::new() };
    use execution::class_authority::{Authority,Kind,Visibility};
    let authority=if p.type_infos.iter().any(|t|!t.declared.is_empty() || t.dynamic || t.readonly_class || t.kind!=Kind::Concrete || t.interfaces!=0 || !t.fields.is_empty()) || method_visibility.iter().any(|&v|v!=Visibility::Public) {
        Authority {types:p.type_infos,method_visibility,method_prototypes}
    } else { Authority::empty() };
    execution::class_authority::validate(&authority,&p.classes,&parents,&functions,&bodies,limits).map_err(|_|err(pos,"type graph verification"))?;
    let mut enum_mask=0u64;
    for n in enum_types {
        let id=p.class_plans.iter().position(|plan|plan.name==n).ok_or_else(||err(0,"enum metadata"))?;
        enum_mask |= 1u64<<id;
    }
    Ok(Program{class_defaults:p.class_defaults,deprecations,code:p.code,slots:p.slots,functions,classes:p.classes,parents,traces:Layout{internal_class,hook_names,strict_types,generators,anonymous:anonymous_classes,enum_mask,main:p.sites,bodies,classes:class_names,variables,authority}})
}
