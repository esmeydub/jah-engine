//! Global declarations retain source order. Their bounded, read-only grammar
//! lowers to the ordinary runtime operators instead of folding mutable names.
use super::{err, prec, ByteString, CompileError, I, K, Parser, Token, DEPTH};

pub(super) fn builtin(name: &[u8]) -> bool {
    name.eq_ignore_ascii_case(b"define") || name.eq_ignore_ascii_case(b"defined")
        || name.eq_ignore_ascii_case(b"constant")
}

const MAX_STATIC_NAME: usize = 128;

impl<'a> Parser<'a> {
    pub(super) fn read_global_constant(&mut self, name: &[u8], fallback: Option<&[u8]>, site: usize)
        -> Result<usize, CompileError>
    {
        let copy = |name: &[u8]| {
            if name.len() > MAX_STATIC_NAME || !crate::execution::classes::qualified_identifier(name) {
                return Err(err(site, "global constant name limit"));
            }
            ByteString::from_bytes(name, self.limits.string_bytes)
                .map_err(|_| err(site, "global constant name capacity"))
        };
        if self.php_diagnostics && (name == b"E_STRICT" || fallback == Some(b"E_STRICT")) {
            return Err(err(site, "deprecated global constant requires request diagnostics"));
        }
        let name = copy(name)?;
        let fallback = fallback.map(copy).transpose()?;
        let dst = self.slot()?;
        self.emit_at(I::ReadGlobalConstant { dst, name, fallback }, site, 0)?;
        Ok(dst)
    }

    pub(super) fn global_constant_declaration(&mut self) -> Result<(), CompileError> {
        self.expect(K::ConstKeyword)?;
        loop {
            let token = self.take();
            let K::Name(name) = token.k else { return Err(err(token.pos, "expected constant declaration name")); };
            if name.len() > MAX_STATIC_NAME || !crate::execution::classes::qualified_identifier(name) {
                return Err(err(token.pos, "global constant name limit"));
            }
            let name = ByteString::from_bytes(name, self.limits.string_bytes)
                .map_err(|_| err(token.pos, "global constant name capacity"))?;
            self.expect(K::Assign)?;
            let end = scan(&self.ts, self.at, &mut self.default_work)?;
            let src = self.expr(0, 1)?;
            if self.at != end { return Err(self.error("constant expression lowering mismatch")); }
            self.emit_at(I::DeclareGlobalConstant { name, src }, token.pos, 0)?;
            self.emit(I::Clear { slot: src })?;
            if self.eat(K::Semi) { return Ok(()); }
            self.expect(K::Comma)?;
        }
    }

    // The opening parenthesis was consumed by call(). bind_arguments snapshots
    // each operand in source order, including named arguments, before execution.
    pub(super) fn global_constant_call(&mut self, name: &[u8], depth: usize, site: usize)
        -> Result<usize, CompileError>
    {
        if name.eq_ignore_ascii_case(b"define") {
            let names = [Some(b"constant_name".as_slice()), Some(b"value".as_slice()), Some(b"case_insensitive".as_slice())];
            let [name, value, case_insensitive, ..] = self.bind_arguments(&names, 0, None, depth)?;
            let name = name.ok_or_else(|| self.error("missing required define name"))?;
            let value = value.ok_or_else(|| self.error("missing required define value"))?;
            let dst = self.slot()?;
            self.emit_at(I::DefineGlobalConstant { dst, name, value, case_insensitive }, site,
                if case_insensitive.is_some() { 3 } else { 2 })?;
            for slot in [Some(name), Some(value), case_insensitive].into_iter().flatten() {
                self.emit(I::Clear { slot })?;
            }
            Ok(dst)
        } else {
            let defined = name.eq_ignore_ascii_case(b"defined");
            let names = [Some(if defined { b"constant_name".as_slice() } else { b"name".as_slice() })];
            let [name, ..] = self.bind_arguments(&names, 0, None, depth)?;
            let name = name.ok_or_else(|| self.error("missing required constant name"))?;
            let dst = self.slot()?;
            self.emit_at(I::LookupGlobalConstant { dst, name, defined }, site, 1)?;
            self.emit(I::Clear { slot: name })?;
            Ok(dst)
        }
    }
}

// A grammar-only scan; it never reads the constant registry or evaluates an
// operator. Even an inactive branch must be legal constant-expression syntax.
pub(super) fn scan(tokens: &[Token<'_>], start: usize, work: &mut usize) -> Result<usize, CompileError> {
    let mut cursor = Cursor { tokens, at: start, work };
    cursor.expr(0, 0)?;
    if !matches!(cursor.token().k, K::Comma | K::Semi) {
        return Err(err(cursor.token().pos, "unsupported operation in global constant expression"));
    }
    Ok(cursor.at)
}

struct Cursor<'t, 'a, 'w> { tokens: &'t [Token<'a>], at: usize, work: &'w mut usize }
impl<'a> Cursor<'_, 'a, '_> {
    fn token(&self) -> Token<'a> {
        self.tokens.get(self.at).copied().unwrap_or(Token { k: K::Eof, pos: self.tokens.last().map_or(0, |t| t.pos) })
    }
    fn take(&mut self) -> Result<Token<'a>, CompileError> {
        let token = self.token();
        *self.work = self.work.checked_sub(1).ok_or_else(|| err(token.pos, "global constant expression work limit"))?;
        if token.k != K::Eof { self.at += 1; }
        Ok(token)
    }
    fn expect(&mut self, kind: K<'a>) -> Result<(), CompileError> {
        if self.token().k != kind { return Err(err(self.token().pos, "invalid global constant expression delimiter")); }
        self.take()?;
        Ok(())
    }
    fn name_tail(&mut self) -> Result<(), CompileError> {
        while self.token().k == K::NamespaceSeparator {
            self.take()?;
            let token = self.take()?;
            if !matches!(token.k, K::Name(_) | K::Count) { return Err(err(token.pos, "expected constant name component")); }
        }
        Ok(())
    }
    fn prefix(&mut self, depth: usize) -> Result<(), CompileError> {
        if depth > DEPTH { return Err(err(self.token().pos, "global constant expression nesting limit")); }
        let token = self.take()?;
        match token.k {
            K::Num(_) | K::Str(_, _) | K::NameLiteral(_) | K::ConstantName(_, _) | K::True | K::False | K::Null => {},
            K::Name(_) | K::Count => self.name_tail()?,
            K::Namespace | K::NamespaceSeparator => {
                if token.k == K::Namespace { self.expect(K::NamespaceSeparator)?; }
                let name = self.take()?;
                if !matches!(name.k, K::Name(_) | K::Count) { return Err(err(name.pos, "expected constant name")); }
                self.name_tail()?;
            },
            K::Lp => { self.expr(0, depth + 1)?; self.expect(K::Rp)?; },
            K::Add | K::Sub | K::Not | K::BitNot => self.expr(if token.k == K::Not { 60 } else { 70 }, depth + 1)?,
            K::Ls | K::Array => {
                let close = if token.k == K::Array { self.expect(K::Lp)?; K::Rp } else { K::Rs };
                if self.token().k != close {
                    loop {
                        if self.token().k == K::Ellipsis {
                            self.take()?;
                            // A literal array is admissible with ordinary
                            // spread semantics. Other values need the
                            // separate constant-expression failure path.
                            if !matches!(self.token().k, K::Ls | K::Array) {
                                return Err(err(self.token().pos, "expected literal array in constant unpack"));
                            }
                            self.prefix(depth + 1)?;
                        } else {
                            self.expr(0, depth + 1)?;
                            if self.token().k == K::Arrow { self.take()?; self.expr(0, depth + 1)?; }
                        }
                        if self.token().k == close { break; }
                        self.expect(K::Comma)?;
                        if self.token().k == close { break; }
                    }
                }
                self.expect(close)?;
            },
            _ => return Err(err(token.pos, "unsupported operation in global constant expression")),
        }
        // Class-constant syntax has no argument list. Resolution happens
        // in the linker before the regular expression compiler runs.
        if self.token().k == K::Scope && matches!(token.k, K::Name(_) | K::Count | K::Namespace | K::NamespaceSeparator) {
            self.take()?;
            let member = self.take()?;
            if !matches!(member.k, K::Class | K::Name(_)) || self.token().k == K::Lp {
                return Err(err(member.pos, "expected class constant name"));
            }
        }
        let literal_receiver = matches!(token.k,
            K::Num(_) | K::Str(..) | K::NameLiteral(_) | K::Null | K::True | K::False)
            || matches!(token.k, K::Name(name) if super::SourceConstant::named(name).is_some());
        if literal_receiver && matches!(self.token().k, K::Member | K::NullsafeMember) {
            self.take()?;
            let field = self.take()?;
            if !matches!(field.k, K::Name(_)) {
                return Err(err(field.pos, "expected literal property name"));
            }
        }
        while self.token().k == K::Ls {
            self.take()?;
            self.expr(0, depth + 1)?;
            self.expect(K::Rs)?;
        }
        Ok(())
    }
    fn expr(&mut self, min: u8, depth: usize) -> Result<(), CompileError> {
        self.prefix(depth)?;
        let mut last_nonassoc = 0;
        loop {
            let token = self.token();
            let kind = token.k;
            if kind == K::Coalesce {
                if prec::COALESCE < min { break; }
                self.take()?;
                self.expr(prec::COALESCE, depth + 1)?;
                last_nonassoc = 0;
                continue;
            }
            if kind == K::Question {
                if prec::TERNARY < min { break; }
                self.take()?;
                let short = self.token().k == K::Colon;
                if last_nonassoc == prec::TERNARY || last_nonassoc == prec::SHORT_TERNARY && !short {
                    return Err(err(token.pos, "chained global constant ternary requires parentheses"));
                }
                if !short { self.expr(0, depth + 1)?; }
                self.expect(K::Colon)?;
                self.expr(prec::TERNARY + 1, depth + 1)?;
                last_nonassoc = if short { prec::SHORT_TERNARY } else { prec::TERNARY };
                continue;
            }
            let logical = prec::logical(kind);
            let power = if kind == K::WordXor { prec::WORD_XOR }
                else if logical != 0 { logical }
                else if let Some((_, power)) = prec::binary(kind) { power }
                else { break; };
            if power < min { break; }
            if matches!(power, prec::EQUALITY | prec::RELATIONAL) && last_nonassoc == power {
                return Err(err(token.pos, "chained global constant comparison requires parentheses"));
            }
            last_nonassoc = if matches!(power, prec::EQUALITY | prec::RELATIONAL) { power } else { 0 };
            self.take()?;
            self.expr(if kind == K::Pow { power } else { power + 1 }, depth + 1)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::{compile, compile_source_with_diagnostics, DEFAULT_LIMITS};

    #[test]
    fn global_constant_grammar_rejects_effects_even_in_inactive_branches() {
        for source in [
            "<?php const X = false && strlen('x');",
            "<?php const X = true ? 1 : $missing;",
            "<?php const X = [1, &OTHER];",
            "<?php const X = [new stdClass];",
            "<?php const X = ($v = 1);",
            "<?php const X = C::VALUE;",
            "<?php const X = C::method();",
            "<?php const X = [1, ...OTHER];",
            "<?php const X = 1 ? 2 : 3 ? 4 : 5;",
            "<?php if (true) { const X = 1; }",
            "<?php function f() { const X = 1; }",
        ] {
            assert!(compile(source.as_bytes(), DEFAULT_LIMITS).is_err(), "{source}");
        }
    }

    #[test]
    fn declarations_preserve_order_and_runtime_short_circuit_grammar() {
        let program = compile(br"<?php
            define('FIRST', 1);
            const A = FIRST + 2, B = [A, 'row' => [4, 5]];
            const C = B['row'][1] + 2;
            const D = false && ABSENT;
            const E = true ? C : ABSENT;
            const F = AnyClass::class;
            echo E;", DEFAULT_LIMITS).unwrap();
        let code = program.instructions();
        let define = code.iter().position(|i| matches!(i, I::DefineGlobalConstant { .. })).unwrap();
        let declared: Vec<_> = code.iter().enumerate().filter_map(|(at, i)| {
            if let I::DeclareGlobalConstant { name, .. } = i { Some((at, name.as_bytes())) } else { None }
        }).collect();
        assert!(define < declared[0].0);
        assert_eq!(declared.iter().map(|(_, name)| *name).collect::<Vec<_>>(),
            vec![b"A".as_slice(), b"B", b"C", b"D", b"E", b"F"]);
        assert!(code.iter().any(|i| matches!(i, I::ReadGlobalConstant { name, .. } if name.as_bytes() == b"ABSENT")));
        assert!(code.iter().any(|i| matches!(i, I::JumpIfFalse { .. })));
    }

    #[test]
    fn exact_imports_and_qualified_reads_never_receive_fallback() {
        let program = compile(br"<?php namespace Demo;
            use const Vendor\VALUE as Imported;
            echo Plain, Imported, namespace\Local, \GlobalName, Sub\Name;", DEFAULT_LIMITS).unwrap();
        let names: Vec<_> = program.instructions().iter().filter_map(|i| {
            if let I::ReadGlobalConstant { name, fallback, .. } = i {
                Some((name.as_bytes(), fallback.as_ref().map(ByteString::as_bytes)))
            } else { None }
        }).collect();
        assert_eq!(names, vec![
            (b"Demo\\Plain".as_slice(), Some(b"Plain".as_slice())),
            (b"Vendor\\VALUE".as_slice(), None),
            (b"Demo\\Local".as_slice(), None),
            (b"GlobalName".as_slice(), None),
            (b"Demo\\Sub\\Name".as_slice(), None),
        ]);
    }

    #[test]
    fn scalar_defaults_are_not_widened_to_mutable_constant_dependencies() {
        for source in [
            "<?php const VALUE = 3; function f($x = VALUE) {}",
            "<?php namespace N; const PHP_INT_SIZE = 3; function f($x = PHP_INT_SIZE) {}",
            "<?php namespace N; use function define as make; make('N\\\\PHP_INT_SIZE', 3); function f($x = PHP_INT_SIZE) {}",
        ] {
            assert!(compile(source.as_bytes(), DEFAULT_LIMITS).is_err(), "{source}");
        }
        for source in [
            "<?php namespace N; function f($x = PHP_INT_SIZE) { return $x; } echo f();",
            "<?php namespace N; use const PHP_INT_SIZE as Size; const X = 3; function f($x = Size) { return $x; } echo f();",
            "<?php namespace N; const X = 3; function f($x = \\PHP_INT_SIZE) { return $x; } echo f();",
        ] {
            assert!(compile(source.as_bytes(), DEFAULT_LIMITS).is_ok(), "{source}");
        }
    }

    #[test]
    fn declaration_import_conflict_is_preserved_as_a_source_diagnostic() {
        for (source, expected) in [
            (br"<?php namespace N; use const Other\VALUE; const VALUE = 1;".as_slice(),
                b"Cannot declare const N\\VALUE because the name is already in use".as_slice()),
            (br"<?php namespace N; const VALUE = 1; use const Other\VALUE; echo 'unreachable';".as_slice(),
                b"Cannot use const Other\\VALUE as VALUE because the name is already in use".as_slice()),
        ] {
            let error = compile_source_with_diagnostics(source, DEFAULT_LIMITS).unwrap_err();
            let diagnostic = error.declaration.unwrap();
            assert!(!diagnostic.parse);
            assert_eq!(diagnostic.message.as_bytes(), expected);
        }
    }

    #[test]
    fn source_names_and_constant_grammar_have_explicit_bounds() {
        let source = format!("<?php const {} = 1;", "A".repeat(MAX_STATIC_NAME + 1));
        assert!(compile(source.as_bytes(), DEFAULT_LIMITS).is_err());
        let source = format!("<?php const X = {}1{};", "(".repeat(60), ")".repeat(60));
        assert!(compile(source.as_bytes(), DEFAULT_LIMITS).is_err());
        let (tokens, _) = crate::compiler::lex(b"<?php const X = 1;").unwrap();
        let start = tokens.iter().position(|t| t.k == K::Assign).unwrap() + 1;
        assert_eq!(scan(&tokens, start, &mut 0).unwrap_err().message, "global constant expression work limit");
        for source in [
            "<?php function define($a, $b) {}",
            "<?php function defined($a) {}",
            "<?php function constant($a) {}",
        ] {
            assert!(compile(source.as_bytes(), DEFAULT_LIMITS).is_err(), "{source}");
        }
    }
}
