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
pub(crate) mod number_literal;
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
pub struct Program { hook_dispatch: bool, generator_dispatch: bool, nullsafe_unwind: bool, callback_dispatch: bool, spread: bool, class_defaults: bool, typed_property_aliases: bool, code: Vec<I>, slots: usize, functions: Vec<Function>, classes: Vec<execution::Class>, parents: Vec<Option<usize>>, traces: Layout, deprecations: Vec<(u32, &'static [u8])> }
impl Program {
    /// The unit interpreter retains declaration order and static defaults.
    pub fn needs_hook_dispatch(&self) -> bool { self.hook_dispatch }
    pub fn needs_generator_dispatch(&self) -> bool { self.generator_dispatch }
    pub fn needs_generator_spread(&self) -> bool { self.spread }
    pub fn needs_class_defaults(&self) -> bool { self.class_defaults }
    pub fn needs_nullsafe_unwind(&self) -> bool { self.nullsafe_unwind }
    pub fn needs_callback_dispatch(&self) -> bool { self.callback_dispatch }
    pub fn needs_typed_property_aliases(&self) -> bool { self.typed_property_aliases }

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
enum K<'a> { Eof, Cast(CastKind), BoolCast, Silence, Dollar, Function, Fn, Class, Namespace, Use, ConstKeyword, NamespaceBoundary, Extends, Implements, Interface, Abstract, Final, Readonly, Private, Protected, InstanceOf, Public, Static, Scope, New, Array, List, Match, Default, Isset, Empty, Amp, Ellipsis, Member, NullsafeMember, Name(&'a [u8]), NameLiteral(&'a [u8]), FoldedName(&'a [u8]), AliasConflict(&'a [u8],bool,usize), ConstantName(&'a [u8], Option<&'a [u8]>), Var(&'a [u8]), InlineText(&'a [u8]), Interpolated(&'a [u8], usize, LiteralKind), Num(&'a [u8]), Str(&'a [u8], LiteralKind), Document(usize), True, False, Null,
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
    if !matches!(s.get(i)?.to_ascii_lowercase(),b'i'|b'f'|b'd'|b's'|b'b'|b'o'|b'a') {return None;}
    let first=i;
    while i-first<7 && s.get(i).is_some_and(u8::is_ascii_alphabetic) {i+=1;}
    let word=&s[first..i];
    while matches!(s.get(i),Some(b' '|b'\t')) {i+=1;}
    if s.get(i)!=Some(&b')') {return None;}
    let k=if word.eq_ignore_ascii_case(b"int") || word.eq_ignore_ascii_case(b"integer") {K::Cast(CastKind::Int)}
        else if word.eq_ignore_ascii_case(b"float") || word.eq_ignore_ascii_case(b"double") {K::Cast(CastKind::Float)}
        else if word.eq_ignore_ascii_case(b"string") || word.eq_ignore_ascii_case(b"binary") {K::Cast(CastKind::String)}
        else if word.eq_ignore_ascii_case(b"object"){K::Cast(CastKind::Object)}
        else if word.eq_ignore_ascii_case(b"array"){K::Cast(CastKind::Array)}
        else if word.eq_ignore_ascii_case(b"bool") || word.eq_ignore_ascii_case(b"boolean") {K::BoolCast}
        else {return None;};
    Some((k,i+1))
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
    lex_units::<false>(s,inspect,linking, &mut Vec::new())
}
// Unit trees keep the original identifiers and defer interpolation. Specialize
// that mode once so its hot token loop can omit bytecode-only classification.
fn lex_units<'a, const UNITS: bool>(
    s: &'a [u8], inspect: bool, linking: bool, comments: &mut Vec<(usize, usize, usize)>,
) -> Result<(Vec<Token<'a>>, Vec<document::Document<'a>>), CompileError> {
    let inspect = UNITS || inspect;
    let linking = UNITS || linking;
    if s.len() > if UNITS {SOURCE_LIMIT*8}else{SOURCE_LIMIT} { return Err(err(0, "source limit")); }
    let mut ts = Vec::new();
    if UNITS {
        // A hint only. push_token still enforces the original logical limit.
        let _ = ts.try_reserve_exact((s.len() / 4).min(8192));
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
            i += 2;
            if UNITS && tail.starts_with(b"/**") && tail.get(3).is_some_and(|&byte| space(byte)) {
                if let Some(last) = comments.last_mut().filter(|last| last.0 == ts.len()) {
                    *last = (ts.len(), pos, i);
                } else {
                    if comments.len() >= 4096 { return Err(err(pos, "doc comment limit")); }
                    comments.try_reserve(1).map_err(|_| err(pos, "doc comment reservation"))?;
                    comments.push((ts.len(), pos, i));
                }
            }
            continue;
        }
        let k = if (inspect||linking) && tail.starts_with(b"#["){i+=2;K::Ls} else if c == b'(' {
            if let Some((k,end))=cast_token(s,i) {i=end;k} else {i+=1;K::Lp}
        } else if linking && !UNITS && tail.starts_with(b"${") {
            let end=tail.iter().position(|&c|c==b'}').ok_or_else(||err(pos,"unterminated variable"))?;
            let key=&tail[2..end];
            let name=if key.eq_ignore_ascii_case(b"true"){b"1".as_slice()}
                else if key.eq_ignore_ascii_case(b"false")||key.eq_ignore_ascii_case(b"null"){b"".as_slice()}
                else if decimal_variable(key){key}
                else if key.len()>=2 && matches!(key[0],39|34) && key[0]==key[key.len()-1] && key[1..key.len()-1].iter().copied().all(ident_more){
                    &key[1..key.len()-1]
                }else{return Err(err(pos,"unsupported variable name"))};
            if special_variable(name){return Err(err(pos,"special variable unsupported"))}
            i+=end+1;
            K::Var(name)
        } else if UNITS && c == b'$' && s[i + 1..].iter().copied().find(|&next| !space(next)) == Some(b'{') {
            i += 1;
            K::Dollar
        } else if c == b'$' {
            i += 1; let start = i;
            while UNITS && s.get(i) == Some(&b'$') { i += 1; }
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
        b"ARRAY_FILTER_USE_BOTH" => Some(1),
        b"ARRAY_FILTER_USE_KEY" => Some(2),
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
struct Parser<'a> { callback_dispatch: bool, spread: bool, class_defaults: bool, attributes:link::attributes::Attributes, request:Option<usize>,destructors:bool, handlers:Option<usize>, static_roots:Vec<(usize,usize,usize)>, global_returns:link::globals::Plans<'a>,global_names:Vec<&'a [u8]>, labels:link::Labels<'a>, linking:bool, named_callable: Option<(Option<usize>, &'a [u8])>, closure_lines: Vec<u32>, closure_type_scope: Option<usize>, default_work: usize, destructure_work: usize, declaration: Option<DeclarationDiagnostic>, source: &'a [u8], source_path: Option<&'a Path>, return_type: Option<ReturnType>, php_diagnostics: bool, sites: Vec<Site>, line_breaks: Vec<usize>, protected_depth: usize, finally_depth: usize, signatures: Vec<Signature<'a>>, ts: Vec<Token<'a>>, at: usize, arrow_capture: Option<ArrowCapture<'a>>, vars: Vec<(&'a [u8],usize)>, code: Vec<I>, slots: usize, limits: Limits, loops: Vec<LoopContext>, symbols: Vec<Symbol<'a>>, emitted: usize, has_word_logic: bool, nested_paths: bool, closed_foreach: bool, class_plans:Vec<classes::ClassPlan<'a>>, classes:Vec<execution::Class>, in_method:bool, method_body:bool, closure_this:bool,optional_receiver:bool, class_metadata_left:usize, type_infos:Vec<execution::class_authority::TypeInfo>, lexical_class:Option<usize>, typed_properties:bool }
mod expressions;
mod objects;
mod calls;
mod functions;
mod native_array_arguments;
mod closures;
mod declarations;
mod assignments;
mod statements;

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
        self.sites.push(Site { pc, line: self.line(offset), supplied, direct:false,quiet_undefined_receiver:false,called_class:None });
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
        let value = number_literal::read(raw).ok_or_else(|| err(pos, "invalid numeric literal"))?;
        if self.source_path.is_none() && !self.php_diagnostics {
            if let Value::Float(number) = value {
                if explicit_radix(raw).is_some() || !raw.iter().any(|byte| matches!(byte, b'.' | b'e' | b'E')) {
                    return Err(err(pos, "integer literal out of scope"));
                }
                if !number.is_finite() {
                    return Err(err(pos, "float literal out of scope"));
                }
            }
        }
        match value {
            Value::Int(value) => Ok(Value::Int(if negative { -value } else { value })),
            Value::Float(value) => Ok(Value::Float(if negative { -value } else { value })),
            _ => unreachable!("number literal returns a numeric value"),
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

/// Return a native parser diagnostic for a dynamic unit when the compiler
/// recognizes the syntax error. Unsupported lowering alone is inconclusive.
pub(crate) fn eval_parse_error(source: &[u8]) -> Option<(usize, ByteString)> {
    let error = compile_source_with_diagnostics(source, DEFAULT_LIMITS).err()?;
    if let Some(diagnostic) = error.declaration {
        return diagnostic.parse.then_some((error.offset, diagnostic.message));
    }
    if error.message != "unexpected token" {
        return None;
    }
    diagnostics::eval_statement_terminator(source, error.offset)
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
    // The compiled generator's synthetic iterator frame has no original
    // callable arguments. Retain the unit frame whenever PHP can observe it.
    let observable_generator_trace = php_diagnostics && (original.iter().any(|token| {
        token.k == K::Throw || matches!(token.k, K::Name(name) if
            name.eq_ignore_ascii_case(b"debug_backtrace") || name.eq_ignore_ascii_case(b"debug_print_backtrace"))
    }) || original.windows(3).any(|call| {
        call[0].k == K::Member && call[2].k == K::Lp
            && matches!(call[1].k, K::Name(name) if name.eq_ignore_ascii_case(b"throw"))
    }));
    let callback_autoload = php_diagnostics && original.iter().any(|token|
        matches!(token.k, K::Name(name) if name.eq_ignore_ascii_case(b"spl_autoload_register")));
    // A dynamic call can receive a native function through a returned value.
    // The bytecode targets only its own callable table. Keep that path for
    // chained calls without a native function reference.
    let chained_call = php_diagnostics && original.windows(2).any(|pair|
        matches!((pair[0].k, pair[1].k), (K::Rp, K::Lp)))
        && original.iter().any(|token| matches!(token.k, K::Str(name, _) if execution::units::is_request_function(name)));
    let pointer_callback = original.windows(2).any(|pair| matches!((pair[0].k, pair[1].k), (K::Var(_), K::Lp)))
        && original.iter().any(|token| matches!(token.k, K::Str(name, _) if execution::units::is_mutable_array_function(name)));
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
    let mut hook_dispatch=false;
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
        if deferred_traits {raw} else {link::prepare(raw,source,&mut hook_names,&mut hook_dispatch,php_diagnostics)?}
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
    let ts=if deferred_traits {link::prepare(ts,source,&mut hook_names,&mut hook_dispatch,php_diagnostics)?}else{ts};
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
    let mut p=Parser{callback_dispatch:false,spread:false,class_defaults:false,attributes,request:None,destructors:false,handlers:None,static_roots:Vec::new(),global_returns,global_names:Vec::new(),labels:Default::default(),linking,named_callable:None,closure_lines:Vec::new(),closure_type_scope:None,default_work:constant_expression::WORK_LIMIT,destructure_work:destructure::SCAN_WORK, declaration:None,source,source_path,return_type:None,php_diagnostics,sites:Vec::new(),line_breaks,protected_depth:0,finally_depth:0,signatures,ts,at:0,arrow_capture:None,vars:Vec::new(),code:Vec::new(),slots:0,limits,loops:Vec::new(),symbols:Vec::new(),emitted:0,has_word_logic,nested_paths,closed_foreach,class_plans,classes:Vec::new(),in_method:false,method_body:false,closure_this:false,optional_receiver:false,class_metadata_left:execution::CLASS_METADATA_LIMIT,type_infos:Vec::new(),lexical_class:None,typed_properties};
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
            let closure = (function == &b"{closure}".as_slice()).then(|| {
                p.symbols.iter().filter_map(|symbol|symbol.closure_identity.as_ref())
                    .find(|identity|identity.source_offset==origin)
            }).flatten();
            let label = if let Some((identity, path)) = closure.zip(source_path) {
                let owner = identity.lexical_class.and_then(|index| p.class_plans.get(index)).map(|class| class.name);
                crate::execution::trace::generator_closure_label(identity, path.as_os_str().as_encoded_bytes(), owner, limits.string_bytes)
                    .map_err(|_|err(pos,"generator closure name"))?
            } else {
                let label=if let Some(owner)=owner {
                    ByteString::from_slices(&[owner.name,b"::",function],limits.string_bytes,limits.string_bytes)
                }else{ByteString::from_bytes(function,limits.string_bytes)};
                label.map_err(|_|err(pos,"generator name"))?
            };
            generators.push((idx,label));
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
    // The bytecode VM binds untyped property slots. The request interpreter
    // currently owns the coercion contracts shared by typed reference cells.
    let typed_property_aliases = p.typed_properties
        && std::iter::once(p.code.as_slice())
            .chain(functions.iter().map(|function| function.code.as_slice()))
            .any(|code| code.iter().any(|instruction| matches!(instruction, I::PropertyAlias { .. } | I::PropertyBind { .. })));
    let scoped_shutdown = php_diagnostics && functions.iter().zip(&bodies).any(|(function, body)| {
        body.class.is_some() && function.code.iter().any(|op| matches!(op, I::ShutdownRegister { .. }))
    });
    let native_forwarding = php_diagnostics && p.callback_dispatch && p.ts.windows(2).any(|tokens|
        tokens[0].k == K::Lp && matches!(tokens[1].k, K::Str(raw, _) if
            [b"sort".as_slice(), b"rsort", b"asort", b"arsort", b"natsort", b"natcasesort",
             b"usort", b"uasort", b"uksort", b"array_multisort", b"str_replace", b"str_ireplace",
             b"substr_replace"].iter().any(|name| raw.eq_ignore_ascii_case(name))));
    let callback_dispatch = native_forwarding || scoped_shutdown || chained_call || pointer_callback || p.callback_dispatch
        && (functions.iter().any(|function| function.ref_mask != 0)
            || authority.method_visibility.iter().any(|&visibility| visibility != Visibility::Public)
            || strict_types
            || callback_autoload
            || php_diagnostics && parents.iter().any(Option::is_some)
            || php_diagnostics && std::iter::once(p.code.as_slice())
                .chain(functions.iter().map(|function| function.code.as_slice()))
                .any(exceptions::protects_array_callback));
    let nullsafe_unwind = php_diagnostics && nullsafe::needs_request_context(&p.ts);
    // The Unit runtime owns a generator passed into its own suspended
    // frame. The bytecode receiver path cannot re-enter that activation.
    let generator_dispatch = php_diagnostics && !generator_types.is_empty() && (observable_generator_trace || p.ts.windows(6).any(|call| {
        matches!((call[0].k, call[1].k, call[2].k, call[3].k, call[4].k, call[5].k),
            (K::Var(receiver), K::Member, K::Name(method), K::Lp, K::Var(value), K::Rp)
                if receiver == value && method.eq_ignore_ascii_case(b"send"))
    }));
    Ok(Program{hook_dispatch,generator_dispatch,nullsafe_unwind,callback_dispatch,typed_property_aliases,spread:p.spread && !generator_types.is_empty(),class_defaults:p.class_defaults,deprecations,code:p.code,slots:p.slots,functions,classes:p.classes,parents,traces:Layout{internal_class,hook_names,strict_types,generators,anonymous:anonymous_classes,enum_mask,main:p.sites,bodies,classes:class_names,variables,authority}})
}
