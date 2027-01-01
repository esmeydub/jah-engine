//! Bounded lexical name resolution. This pass preserves original source offsets,
//! and only removes namespace delimiters and compile-time import declarations.
//! It never rewrites source text, executes imports, or loads another file.
use super::{err, global_constants, integer_constant, CompileError, DeclarationDiagnostic, K, SourceConstant, Token, SOURCE_LIMIT};
use crate::memory::reserve;

const MAX_SCOPES: usize = 256;
const MAX_IMPORTS: usize = 256;
const MAX_NAME: usize = 128;
const NAME_BYTES: usize = 1024 * 1024;
const LOOKUP_WORK: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind { Plain, Absolute, Relative }
#[derive(Clone, Copy)]
struct Path<'a> { kind: Kind, text: &'a [u8], end: usize }
#[derive(Clone, Copy, PartialEq, Eq)]
enum ImportKind { Class, Function, Constant }
struct Import<'a> { kind: ImportKind, alias: &'a [u8], target: Vec<u8>, pos: usize }
struct Scope<'a> { name: &'a [u8], imports: Vec<Import<'a>> }
#[derive(Clone, Copy)]
struct Scoped<'a> { token: Token<'a>, scope: usize, depth: usize }

pub(super) enum Planned<'a> {
    Original(Token<'a>),
    Name(Vec<u8>, usize),
    Literal(Vec<u8>, usize),
    Constant(Vec<u8>, Option<Vec<u8>>, usize),
}
impl<'a> Planned<'a> {
    pub(super) fn token(&self) -> Token<'_> {
        match self {
            Self::Original(token) => *token,
            Self::Name(name, pos) => Token { k: K::Name(name), pos: *pos },
            Self::Literal(name, pos) => Token { k: K::NameLiteral(name), pos: *pos },
            Self::Constant(name, fallback, pos) => Token { k: K::ConstantName(name, fallback.as_deref()), pos: *pos },
        }
    }
}
fn part<'a>(source: &'a [u8], token: Token<'a>) -> Option<&'a [u8]> {
    match token.k {
        K::Name(name) => Some(name),
        K::Count => source.get(token.pos..token.pos + 5),
        _ => None,
    }
}
fn token<'a>(tokens: &[Token<'a>], at: usize) -> Token<'a> {
    tokens.get(at).copied().unwrap_or(Token { k: K::Eof, pos: 0 })
}
// Keywords may appear as segments of a qualified name.
fn name_segment(source: &[u8], pos: usize) -> Option<&[u8]> {
    let tail = source.get(pos..)?;
    let is_head = |c: u8| c.is_ascii_alphabetic() || c == b'_' || c >= 0x80;
    if !is_head(*tail.first()?) { return None; }
    let len = tail.iter().take_while(|&&c| is_head(c) || c.is_ascii_digit()).count();
    tail.get(..len)
}
fn path<'a>(source: &'a [u8], tokens: &[Token<'a>], at: usize) -> Option<Path<'a>> {
    path_inner(source, tokens, at, false)
}
fn path_inner<'a>(source: &'a [u8], tokens: &[Token<'a>], at: usize, group: bool) -> Option<Path<'a>> {
    let first = token(tokens, at);
    let (kind, start, expected) = match first.k {
        K::NamespaceSeparator => (Kind::Absolute, at + 1, first.pos + 1),
        K::Namespace if token(tokens, at + 1).k == K::NamespaceSeparator
            && token(tokens, at + 1).pos == first.pos + 9 => (Kind::Relative, at + 2, first.pos + 10),
        _ => (Kind::Plain, at, first.pos),
    };
    let initial = token(tokens, start);
    if initial.pos != expected { return None; }
    let qualified = kind != Kind::Plain || token(tokens, start + 1).k == K::NamespaceSeparator;
    let name = part(source, initial).or_else(|| qualified.then(|| name_segment(source, initial.pos)).flatten())?;
    let mut end = initial.pos + name.len();
    let mut next = start + 1;
    while token(tokens, next).k == K::NamespaceSeparator {
        let sep = token(tokens, next);
        let suffix = token(tokens, next + 1);
        if sep.pos != end { return None; }
        if group && suffix.k == K::Lb { break; }
        if suffix.pos != end + 1 { return None; }
        end = suffix.pos + name_segment(source, suffix.pos)?.len();
        next += 2;
    }
    Some(Path { kind, text: source.get(initial.pos..end)?, end: next })
}
fn push<T>(vec: &mut Vec<T>, item: T, limit: usize, pos: usize) -> Result<(), CompileError> {
    reserve(vec, 1, limit).map_err(|_| err(pos, "namespace capacity"))?;
    vec.push(item);
    Ok(())
}
fn charge(left: &mut usize, n: usize, pos: usize) -> Result<(), CompileError> {
    *left = left.checked_sub(n).ok_or_else(|| err(pos, "namespace work or byte limit"))?;
    Ok(())
}
fn join(a: &[u8], b: &[u8], pos: usize, bytes: &mut usize) -> Result<Vec<u8>, CompileError> {
    let len = a.len().checked_add(b.len()).and_then(|n| n.checked_add(usize::from(!a.is_empty() && !b.is_empty())))
        .ok_or_else(|| err(pos, "namespace name limit"))?;
    if len > MAX_NAME { return Err(err(pos, "namespace name limit")); }
    charge(bytes, len, pos)?;
    let mut result = Vec::new();
    result.try_reserve_exact(len).map_err(|_| err(pos, "namespace name capacity"))?;
    result.extend_from_slice(a);
    if !a.is_empty() && !b.is_empty() { result.push(b'\\'); }
    result.extend_from_slice(b);
    Ok(result)
}
fn lexical_magic(name: &[u8]) -> bool {
    [b"__NAMESPACE__".as_slice(), b"__CLASS__", b"__FUNCTION__", b"__METHOD__", b"__TRAIT__"]
        .iter().any(|n| name.eq_ignore_ascii_case(n))
}
fn method_label(class: &[u8], method: &[u8], pos: usize, bytes: &mut usize) -> Result<Vec<u8>, CompileError> {
    let len = class.len().checked_add(method.len()).and_then(|n| n.checked_add(2))
        .ok_or_else(|| err(pos, "magic method name limit"))?;
    charge(bytes, len, pos)?;
    let mut result = Vec::new();
    result.try_reserve_exact(len).map_err(|_| err(pos, "magic method name capacity"))?;
    result.extend_from_slice(class);
    result.extend_from_slice(b"::");
    result.extend_from_slice(method);
    Ok(result)
}
struct ClassScope { name: Vec<u8>, parent: Option<Vec<u8>> }
struct FunctionScope { name: Vec<u8>, method: Option<Vec<u8>>, end_depth: usize }
fn leaf(name: &[u8]) -> &[u8] { name.rsplit(|&b| b == b'\\').next().unwrap_or(name) }
pub(super) fn builtin_type(name: &[u8]) -> bool {
    [b"int".as_slice(), b"float", b"string", b"bool", b"array", b"object", b"callable", b"mixed", b"void", b"never", b"null", b"true", b"false", b"iterable", b"self", b"parent", b"static"].iter().any(|n| name.eq_ignore_ascii_case(n))
}

fn same_alias(kind: ImportKind, a: &[u8], b: &[u8]) -> bool {
    if kind == ImportKind::Constant { a == b } else { a.eq_ignore_ascii_case(b) }
}
fn import_kind(k: K<'_>) -> Option<ImportKind> {
    match k { K::Function => Some(ImportKind::Function), K::ConstKeyword => Some(ImportKind::Constant), _ => None }
}
// Import targets are owned only once per bounded alias table. A group prefix
// and suffix need not be contiguous in the source buffer.
fn add_import<'a>(source: &'a [u8], tokens: &[Token<'a>], at: &mut usize,
                  scope: &mut Scope<'a>, kind: ImportKind, path: Path<'a>,
                  prefix: &[u8], pos: usize, imports: &mut usize,
                  bytes: &mut usize) -> Result<(), CompileError> {
    if path.kind == Kind::Relative || !prefix.is_empty() && path.kind != Kind::Plain {
        return Err(err(pos, "invalid import name"));
    }
    *at = path.end;
    let alias = if token(tokens, *at).k == K::As {
        *at += 1;
        let alias = part(source, token(tokens, *at)).ok_or_else(|| err(pos, "expected import alias"))?;
        *at += 1;
        alias
    } else { leaf(path.text) };
    if kind == ImportKind::Class && builtin_type(alias) { return Err(err(pos, "reserved class import alias")); }
    if scope.name.is_empty() && prefix.is_empty() && !path.text.contains(&b'\\') && alias == path.text {
        return Err(err(pos, "global noncompound import diagnostic unsupported"));
    }
    if alias.len() > MAX_NAME || scope.imports.iter().any(|i| i.kind == kind && same_alias(kind, i.alias, alias)) {
        return Err(err(pos, "duplicate or invalid import alias"));
    }
    *imports += 1;
    if *imports > MAX_IMPORTS { return Err(err(pos, "namespace import limit")); }
    let target = join(prefix, path.text, pos, bytes)?;
    push(&mut scope.imports, Import { kind, alias, target, pos }, MAX_IMPORTS, pos)
}

// A lexical import is visible only after its declaration, including when
// two consecutive namespace blocks happen to have the same namespace name.
fn trait_keyword(k: K<'_>) -> bool { matches!(k, K::Name(n) if n.eq_ignore_ascii_case(b"trait")) }
fn flatten<'a>(source: &'a [u8], tokens: &[Token<'a>], trait_module: bool) -> Result<(Vec<Scoped<'a>>, Vec<Scope<'a>>), CompileError> {
    let mut scopes = Vec::new();
    push(&mut scopes, Scope { name: b"", imports: Vec::new() }, MAX_SCOPES, 0)?;
    let mut flat = Vec::new();
    let mut current = 0;
    let mut depth = 0usize;
    let mut parens = 0usize;
    let mut squares = 0usize;
    // The alternative grammar does not have physical braces. Count its
    // bodies in lexical scope so imports remain confined to file scope.
    let mut header = None;
    let mut alternatives: Vec<(K<'a>, usize)> = Vec::new();
    let mut style = None; // true: braced; false: semicolon
    let mut inside = false;
    let mut type_body = false;
    let mut seen_content = false;
    let mut imports = 0usize;
    let mut import_bytes = NAME_BYTES;
    let mut at = 0;
    while at < tokens.len() {
        let t = tokens[at];
        if t.k == K::Eof {
            if depth != 0 || parens != 0 || squares != 0 || inside { return Err(err(t.pos, "unterminated namespace or block")); }
            push(&mut flat, Scoped { token: t, scope: current, depth }, SOURCE_LIMIT + 1, t.pos)?;
            break;
        }
        let boundary = flat.last().is_none_or(|previous: &Scoped<'_>| previous.scope != current
            || matches!(previous.token.k, K::Semi | K::Rb | K::InlineText(_) | K::NamespaceBoundary));
        if t.k == K::Namespace && token(tokens, at + 1).k != K::NamespaceSeparator {
            if depth != 0 || parens != 0 || squares != 0 || !boundary || inside || style.is_none() && seen_content {
                return Err(err(t.pos, "namespace declaration must be at file scope"));
            }
            let mut end = at + 1;
            let name = if token(tokens, end).k == K::Lb { b"".as_slice() } else {
                let p = path(source, tokens, end).or_else(|| {
                    let first = token(tokens, end);
                    if first.k == K::Eof { return None; }
                    name_segment(source, first.pos).map(|text| Path { kind: Kind::Plain, text, end: end + 1 })
                }).ok_or_else(|| err(t.pos, "expected namespace name"))?;
                if p.kind != Kind::Plain || p.text.len() > MAX_NAME { return Err(err(t.pos, "invalid namespace name")); }
                if p.text.eq_ignore_ascii_case(b"namespace") {
                    return Err(err(t.pos, "invalid namespace name"));
                }
                end = p.end;
                p.text
            };
            let braced = match token(tokens, end).k {
                K::Lb => true,
                K::Semi if !name.is_empty() => false,
                _ => return Err(err(t.pos, "expected namespace delimiter")),
            };
            if style.is_some_and(|old| old != braced) { return Err(err(t.pos, "mixed namespace declaration styles")); }
            style = Some(braced);
            inside = braced;
            current = scopes.len();
            push(&mut scopes, Scope { name, imports: Vec::new() }, MAX_SCOPES, t.pos)?;
            push(&mut flat, Scoped { token: Token { k: K::NamespaceBoundary, pos: t.pos }, scope: current, depth }, SOURCE_LIMIT + 1, t.pos)?;
            at = end + 1;
            continue;
        }
        if style == Some(true) && !inside {
            // A close tag contributes an implicit semicolon; do not admit real
            // statements or nonempty inline text outside bracketed namespaces.
            if t.k == K::Semi && source.get(t.pos..t.pos + 2) == Some(b"?>") {
                at += 1;
                continue;
            }
            return Err(err(t.pos, "code outside bracketed namespace"));
        }
        if inside && depth == 0 && parens == 0 && squares == 0 && t.k == K::Rb {
            inside = false;
            push(&mut flat, Scoped { token: Token { k: K::NamespaceBoundary, pos: t.pos }, scope: current, depth }, SOURCE_LIMIT + 1, t.pos)?;
            at += 1;
            continue;
        }
        if t.k == K::Use && token(tokens, at + 1).k == K::Lp
            && at > 0 && token(tokens, at - 1).k == K::Rp {
            // Lexical anonymous-function `use (...)` is not a namespace import.
            // Leave its spelling and capture operands untouched.
            seen_content = true;
            push(&mut flat, Scoped { token: t, scope: current, depth }, SOURCE_LIMIT + 1, t.pos)?;
            at += 1;
            continue;
        }
        if trait_module && depth == 0 && parens == 0 && squares == 0
            && (t.k == K::Class || trait_keyword(t.k))
            && matches!(token(tokens, at + 1).k, K::Name(_))
            && at.checked_sub(1).is_none_or(|i| tokens[i].k != K::Scope) {
            type_body = true;
        }
        if t.k == K::Use && !(trait_module && type_body && depth == 1 && parens == 0 && squares == 0) {
            if depth != 0 || parens != 0 || squares != 0 || !boundary { return Err(err(t.pos, "only file scope imports supported")); }
            at += 1;
            let explicit = import_kind(token(tokens, at).k);
            if explicit.is_some() { at += 1; }
            let kind = explicit.unwrap_or(ImportKind::Class);
            let first = path_inner(source, tokens, at, true).ok_or_else(|| err(t.pos, "expected import name"))?;
            if token(tokens, first.end).k == K::NamespaceSeparator && token(tokens, first.end + 1).k == K::Lb {
                if first.kind == Kind::Relative { return Err(err(t.pos, "invalid import prefix")); }
                at = first.end + 2;
                loop {
                    let item_kind = import_kind(token(tokens, at).k);
                    if item_kind.is_some() {
                        if explicit.is_some() { return Err(err(t.pos, "mixed import kinds in typed group")); }
                        at += 1;
                    }
                    let p = path(source, tokens, at).ok_or_else(|| err(t.pos, "expected grouped import name"))?;
                    add_import(source, tokens, &mut at, &mut scopes[current], item_kind.unwrap_or(kind), p,
                               first.text, t.pos, &mut imports, &mut import_bytes)?;
                    match token(tokens, at).k {
                        K::Comma => { at += 1; if token(tokens, at).k == K::Rb { at += 1; break; } },
                        K::Rb => { at += 1; break; },
                        _ => return Err(err(t.pos, "malformed grouped import")),
                    }
                }
                if token(tokens, at).k != K::Semi { return Err(err(t.pos, "expected grouped import terminator")); }
                at += 1;
            } else {
                let mut p = first;
                loop {
                    add_import(source, tokens, &mut at, &mut scopes[current], kind, p, b"", t.pos, &mut imports, &mut import_bytes)?;
                    match token(tokens, at).k {
                        K::Comma => { at += 1; p = path(source, tokens, at).ok_or_else(|| err(t.pos, "expected import name"))?; },
                        K::Semi => { at += 1; break; },
                        _ => return Err(err(t.pos, "malformed import")),
                    }
                }
            }
            seen_content = true;
            push(&mut flat, Scoped { token: Token { k: K::NamespaceBoundary, pos: t.pos }, scope: current, depth }, SOURCE_LIMIT + 1, t.pos)?;
            continue;
        }
        seen_content |= t.k != K::Semi;
        push(&mut flat, Scoped { token: t, scope: current, depth }, SOURCE_LIMIT + 1, t.pos)?;
        match t.k {
            K::Lb => depth += 1,
            K::Rb => {
                if alternatives.last().is_some_and(|&(_, level)| level == depth) {
                    return Err(err(t.pos, "alternative body crosses brace"));
                }
                depth = depth.checked_sub(1).ok_or_else(|| err(t.pos, "unbalanced namespace block"))?;
                if depth == 0 { type_body = false; }
            }
            K::Lp => {
                if parens == 0 {
                    header = at.checked_sub(1).and_then(|i| super::alternative_control::end_for_header(tokens[i].k));
                }
                parens += 1;
            }
            K::Rp => {
                parens = parens.checked_sub(1).ok_or_else(|| err(t.pos, "unbalanced namespace parentheses"))?;
                if parens == 0 {
                    if let Some(close) = header.take() {
                        if token(tokens, at + 1).k == K::Colon {
                            depth += 1;
                            push(&mut alternatives, (close, depth), super::DEPTH, t.pos)?;
                        }
                    }
                }
            }
            end if super::alternative_control::is_end(end) => {
                if alternatives.pop() != Some((end, depth)) || parens != 0 || squares != 0 {
                    return Err(err(t.pos, "unbalanced alternative control body"));
                }
                depth -= 1;
            }
            K::Ls => squares += 1,
            K::Rs => squares = squares.checked_sub(1).ok_or_else(|| err(t.pos, "unbalanced namespace brackets"))?,
            _ => {},
        }
        at += 1;
    }
    Ok((flat, scopes))
}

fn resolve(scope: &Scope<'_>, p: Path<'_>, kind: ImportKind, pos: usize, bytes: &mut usize, work: &mut usize) -> Result<Vec<u8>, CompileError> {
    if p.kind == Kind::Absolute { return join(b"", p.text, pos, bytes); }
    if p.kind == Kind::Relative { return join(scope.name, p.text, pos, bytes); }
    let split = p.text.iter().position(|&b| b == b'\\');
    let head = &p.text[..split.unwrap_or(p.text.len())];
    let lookup_kind = if split.is_some() { ImportKind::Class } else { kind };
    charge(work, scope.imports.len() * (MAX_NAME + 1), pos)?;
    if let Some(import) = scope.imports.iter().find(|i| i.pos < pos && i.kind == lookup_kind && same_alias(lookup_kind, i.alias, head)) {
        return join(&import.target, split.map_or(b"".as_slice(), |n| &p.text[n+1..]), pos, bytes);
    }
    join(scope.name, p.text, pos, bytes)
}

// Only the class/reference positions supported by the existing parser are
// resolved. In particular named arguments and member names remain untouched.
pub(super) fn needs_plan(original: &[Token<'_>]) -> bool {
    original.iter().enumerate().any(|(i,t)|
        matches!(t.k, K::Namespace | K::NamespaceSeparator | K::ConstKeyword)
        || t.k == K::Use && token(original, i + 1).k != K::Lp
        || matches!(t.k, K::Name(n) if lexical_magic(n)))
        || original.windows(2).any(|w| w[0].k == K::Scope && w[1].k == K::Class)
        || original.windows(2).any(|w| w[0].k == K::Count && w[1].k != K::Lp)
}
pub(super) fn plan<'a>(source: &'a [u8], original: &[Token<'a>], php_diagnostics: bool,
                       diagnostic: &mut Option<DeclarationDiagnostic>, trait_module: bool) -> Result<Vec<Planned<'a>>, CompileError> {
    let mut output = Vec::new();
    let (flat, scopes) = flatten(source, original, trait_module)?;
    let mut tokens = Vec::new();
    tokens.try_reserve_exact(flat.len()).map_err(|_| err(0, "namespace token capacity"))?;
    tokens.extend(flat.iter().map(|item| item.token));
    let mut bytes = NAME_BYTES;
    let mut work = LOOKUP_WORK;
    let mut constant_declarations = Vec::new();
    constant_declarations.try_reserve_exact(tokens.len()).map_err(|_| err(0, "constant declaration map capacity"))?;
    constant_declarations.resize(tokens.len(), false);
    // Identify declaration names before resolving expressions; commas nested
    // in arrays or parentheses cannot be mistaken for new declarations.
    for (at, item) in flat.iter().enumerate() {
        if item.depth != 0 || item.token.k != K::ConstKeyword { continue; }
        let mut name_at = at + 1;
        loop {
            let declared = token(&tokens, name_at);
            if part(source, declared).is_none() || token(&tokens, name_at + 1).k != K::Assign {
                return Err(err(declared.pos, "expected unqualified constant declaration name"));
            }
            constant_declarations[name_at] = true;
            let end = global_constants::scan(&tokens, name_at + 2, &mut work)?;
            if token(&tokens, end).k == K::Semi { break; }
            name_at = end + 1;
        }
    }
    // Historic builtin defaults can still fold when this closed module has
    // no operation capable of creating a namespaced constant. With mutable
    // definitions present, an unqualified builtin must use runtime fallback;
    // deferred defaults remain outside the R30 grammar instead of misfolding.
    let mutable_constants = constant_declarations.iter().any(|&declared| declared)
        || tokens.windows(2).any(|pair| matches!(pair[0].k, K::Name(name) if name.eq_ignore_ascii_case(b"define")) && pair[1].k == K::Lp)
        || scopes.iter().any(|scope| scope.imports.iter().any(|import| import.kind == ImportKind::Function && import.target.eq_ignore_ascii_case(b"define")));
    let mut functions = Vec::<Vec<u8>>::new();
    // First discover unconditional user functions; unqualified calls prefer
    // their namespace's function, then fall back to the global function table.
    for (at, item) in flat.iter().enumerate() {
        if item.depth != 0 || item.token.k != K::Function { continue; }
        let t = token(&tokens, at + 1);
        if let Some(name) = part(source, t) {
            let scope = &scopes[item.scope];
            if scope.name.is_empty() && name.eq_ignore_ascii_case(b"count") { return Err(err(t.pos, "cannot redeclare count")); }
            let full = join(scope.name, name, t.pos, &mut bytes)?;
            if scope.imports.iter().any(|i| i.kind == ImportKind::Function && i.alias.eq_ignore_ascii_case(name) && !i.target.eq_ignore_ascii_case(&full)) {
                if php_diagnostics && scope.imports.iter().any(|i| i.pos<t.pos && i.kind==ImportKind::Function && i.alias.eq_ignore_ascii_case(name)){
                    let message=crate::ByteString::from_slices(&[b"Cannot redeclare function ",&full,b"() (previously declared as local import)"],8192,8192).map_err(|_|err(t.pos,"name capacity"))?;
                    *diagnostic=Some(DeclarationDiagnostic{active_file:true,parse:false,message});
                }
                return Err(err(t.pos, "function declaration conflicts with import"));
            }
            push(&mut functions, full, crate::execution::MAX_FUNCTIONS, t.pos)?;
        }
    }
    // Mark declaration type tokens. Parameter defaults remain expressions and
    // never participate in class-name resolution merely by being in a header.
    let mut returns = Vec::new();
    returns.try_reserve_exact(tokens.len()).map_err(|_| err(0, "namespace return type capacity"))?;
    returns.resize(tokens.len(), false);
    for (at, t) in tokens.iter().enumerate() {
        let open = match t.k {
            K::Function | K::Fn if token(&tokens, at + 1).k == K::Lp => at + 1,
            K::Function if part(source, token(&tokens, at + 1)).is_some()
                && token(&tokens, at + 2).k == K::Lp => at + 2,
            _ => continue,
        };
        let mut end = open + 1;
        let mut nesting = 1usize;
        let mut squares = 0usize;
        let mut braces = 0usize;
        let mut parameter_start = true;
        while end < tokens.len() && nesting != 0 {
            charge(&mut work, 1, t.pos)?;
            if parameter_start {
                if let Some(type_end) = super::parameters::scan_prefix(&tokens, end) {
                    for typed in &mut returns[end..type_end] { *typed = true; }
                }
                parameter_start = false;
            }
            match tokens[end].k {
                K::Lp => nesting += 1,
                K::Rp => nesting -= 1,
                K::Ls => squares += 1,
                K::Rs => squares = squares.saturating_sub(1),
                K::Lb => braces += 1,
                K::Rb => braces = braces.saturating_sub(1),
                K::Comma if nesting == 1 && squares == 0 && braces == 0 => parameter_start = true,
                K::Eof => break,
                _ => {},
            }
            end += 1;
        }
        if token(&tokens, end).k == K::Use && token(&tokens, end + 1).k == K::Lp {
            end += 2;
            while end < tokens.len() && !matches!(tokens[end].k, K::Rp | K::Eof) {
                charge(&mut work, 1, t.pos)?;
                end += 1;
            }
            if token(&tokens, end).k == K::Rp { end += 1; }
        }
        if token(&tokens, end).k == K::Colon {
            end += 1;
            while end < tokens.len() && !matches!(tokens[end].k, K::Arrow | K::Lb | K::Rb | K::Semi | K::NamespaceBoundary | K::Eof) {
                charge(&mut work, 1, t.pos)?;
                returns[end] = true;
                end += 1;
            }
        }
    }
    let mut interface_names=Vec::new();
    interface_names.try_reserve_exact(tokens.len()).map_err(|_|err(0,"namespace interface name capacity"))?;
    interface_names.resize(tokens.len(),false);
    for (i,t) in tokens.iter().enumerate() {
        if t.k==K::Implements || t.k==K::Extends && i>=2 && tokens[i-2].k==K::Interface {
            let mut j=i+1;
            while j<tokens.len() {
                charge(&mut work,1,t.pos)?;
                let Some(name)=path(source,&tokens,j) else { break; };
                interface_names[j]=true;
                j=name.end;
                if token(&tokens,j).k!=K::Comma { break; }
                j+=1;
            }
        }
    }
    let mut trait_clause = None;
    let mut trait_body = false;
    let mut at = 0;
    let mut catching = false;
    let mut class_scope: Option<ClassScope> = None;
    let mut function_scope: Option<FunctionScope> = None;
    while at < tokens.len() {
        let t = tokens[at];
        let pos = t.pos;
        if t.k == K::Semi && flat[at].depth==1 && function_scope.as_ref().is_some_and(|f|f.end_depth==2) { function_scope=None; }
        if t.k == K::Rb {
            if function_scope.as_ref().is_some_and(|f| f.end_depth == flat[at].depth) { function_scope = None; }
            if flat[at].depth == 1 { class_scope = None; trait_body = false; }
        }
        let previous = at.checked_sub(1).map_or(K::Eof, |i| tokens[i].k);
        if t.k == K::Catch { catching = true; }
        if t.k == K::Rp { catching = false; }
        let scope = &scopes[flat[at].scope];
        // The contextual word in an asymmetric property modifier is part of
        // the declaration grammar, even when a constant import is named set.
        if super::classes::setter_at(&tokens, at).is_some() {
            let end = at + super::classes::SETTER_WIDTH;
            for &modifier in &tokens[at..end] {
                push(&mut output, Planned::Original(modifier), SOURCE_LIMIT + 1, modifier.pos)?;
            }
            at = end;
            continue;
        }
        if trait_module && flat[at].depth == 0 && trait_keyword(t.k)
            && matches!(token(&tokens, at + 1).k, K::Name(_))
            && token(&tokens, at + 2).k == K::Lb {
            push(&mut output, Planned::Original(t), SOURCE_LIMIT + 1, pos)?;
            at += 1;
            continue;
        }
        if trait_module && class_scope.is_some() && t.k == K::Use && flat[at].depth == 1 {
            trait_clause = Some(false);
        }
        if let Some(adaptations) = trait_clause {
            let preference = matches!(previous, K::Name(n) if n.eq_ignore_ascii_case(b"insteadof"));
            let excluded = adaptations && previous == K::Comma;
            if t.k != K::Use {
                if let Some(p) = path(source, &tokens, at) {
                    if !adaptations || preference || excluded || token(&tokens, p.end).k == K::Scope {
                        let name = resolve(scope, p, ImportKind::Class, pos, &mut bytes, &mut work)?;
                        push(&mut output, Planned::Name(name, pos), SOURCE_LIMIT + 1, pos)?;
                        at = p.end;
                        continue;
                    }
                }
            }
            trait_clause = match (adaptations, t.k) {
                (false, K::Lb) => Some(true),
                (false, K::Semi) | (true, K::Rb) => None,
                _ => Some(adaptations),
            };
            push(&mut output, Planned::Original(t), SOURCE_LIMIT + 1, pos)?;
            at += 1;
            continue;
        }
        let Some(p) = path(source, &tokens, at) else {
            push(&mut output, Planned::Original(t), SOURCE_LIMIT + 1, pos)?;
            at += 1;
            continue;
        };
        let following = token(&tokens, p.end).k;
        let simple = p.kind == Kind::Plain && !p.text.contains(&b'\\');
        let trait_decl = trait_module && trait_keyword(previous) && following == K::Lb;
        let declaration = (trait_decl || matches!(previous,K::Class|K::Interface|K::Function)) && flat[at].depth == 0;
        let member = matches!(previous, K::Member | K::NullsafeMember | K::Scope | K::Function) && !declaration;
        let class_literal = following == K::Scope && token(&tokens, p.end + 1).k == K::Class;
        let argument_label = simple && following == K::Colon && matches!(previous, K::Lp | K::Comma);
        if declaration && !simple { return Err(err(pos, "declaration needs an unqualified name")); }
        let resolved = if constant_declarations[at] {
            if !simple { return Err(err(pos, "declaration needs an unqualified name")); }
            if lexical_magic(p.text) || SourceConstant::named(p.text).is_some() {
                return Err(err(pos, "reserved magic constant declaration name"));
            }
            let full = join(scope.name, p.text, pos, &mut bytes)?;
            if let Some(import) = scope.imports.iter().find(|import| import.kind == ImportKind::Constant
                && import.alias == p.text && import.target != full) {
                let at = if import.pos < pos { pos } else { import.pos };
                if php_diagnostics {
                    let message = if import.pos < pos {
                        crate::ByteString::from_slices(&[b"Cannot declare const ", &full, b" because the name is already in use"], 8192, 8192)
                    } else {
                        crate::ByteString::from_slices(&[b"Cannot use const ", &import.target, b" as ", import.alias, b" because the name is already in use"], 8192, 8192)
                    }.map_err(|_| err(at, "constant declaration diagnostic capacity"))?;
                    *diagnostic = Some(DeclarationDiagnostic { active_file:true, parse: false, message });
                }
                return Err(err(at, "constant declaration conflicts with import"));
            }
            Some(full)
        } else if member {
            if previous == K::Function && flat[at].depth == 1 {
                if let Some(class) = &class_scope {
                    let name = join(b"", p.text, pos, &mut bytes)?;
                    let method = method_label(&class.name, p.text, pos, &mut bytes)?;
                    // Signature-only declarations are cleared on their semicolon.
                    function_scope = Some(FunctionScope { name, method: Some(method), end_depth: 2 });
                }
            }
            if !simple { return Err(err(pos, "qualified member name unsupported")); }
            None
        } else if declaration {
            let full = join(scope.name, p.text, pos, &mut bytes)?;
            if (trait_decl || matches!(previous,K::Class|K::Interface)) && scope.imports.iter().any(|i| i.kind == ImportKind::Class && i.alias.eq_ignore_ascii_case(p.text) && !i.target.eq_ignore_ascii_case(&full)) {
                if php_diagnostics && scope.imports.iter().any(|i| i.pos<pos && i.kind==ImportKind::Class && i.alias.eq_ignore_ascii_case(p.text)){
                    let message=crate::ByteString::from_slices(&[b"Cannot redeclare class ",&full,b" (previously declared as local import)"],8192,8192).map_err(|_|err(pos,"name capacity"))?;
                    *diagnostic=Some(DeclarationDiagnostic{active_file:true,parse:false,message});
                }
                return Err(err(pos, "class declaration conflicts with import"));
            }
            if trait_decl || matches!(previous,K::Class|K::Interface) {
                trait_body = trait_decl;
                let parent = if previous==K::Class && following == K::Extends {
                    let parent_path = path(source, &tokens, p.end + 1).ok_or_else(|| err(pos, "expected parent class name"))?;
                    Some(resolve(scope, parent_path, ImportKind::Class, token(&tokens, p.end + 1).pos, &mut bytes, &mut work)?)
                } else { None };
                class_scope = Some(ClassScope { name: join(b"", &full, pos, &mut bytes)?, parent });
            } else {
                function_scope = Some(FunctionScope { name: join(b"", &full, pos, &mut bytes)?, method: None, end_depth: 1 });
            }
            Some(full)
        } else if class_literal || following == K::Scope || matches!(previous, K::New | K::Extends | K::Implements | K::InstanceOf) || interface_names[at] || catching || returns[at] {
            if simple && builtin_type(p.text) {
                if class_literal {
                    let class = class_scope.as_ref().ok_or_else(|| err(pos, "scoped class literal outside class"))?;
                    let name = if p.text.eq_ignore_ascii_case(b"self") { class.name.as_slice() }
                        else if p.text.eq_ignore_ascii_case(b"parent") { class.parent.as_deref().ok_or_else(|| err(pos, "parent class literal without parent"))? }
                        else { return Err(err(pos, "scoped or reserved class literal unsupported")); };
                    Some(join(b"", name, pos, &mut bytes)?)
                } else { None }
            } else {
                // Preserve absolute builtins for the type parser: it owns PHP's
                // declaration diagnostic (including the original spelling).
                if returns[at] && p.kind == Kind::Absolute && builtin_type(p.text) {
                    for original in &tokens[at..p.end] {
                        push(&mut output, Planned::Original(*original), SOURCE_LIMIT + 1, pos)?;
                    }
                    at = p.end;
                    continue;
                }
                if returns[at] && !simple && builtin_type(p.text) { return Err(err(pos, "qualified builtin type unsupported")); }
                Some(resolve(scope, p, ImportKind::Class, pos, &mut bytes, &mut work)?)
            }
        } else if following == K::Lp {
            let resolved = resolve(scope, p, ImportKind::Function, pos, &mut bytes, &mut work)?;
            charge(&mut work, (scope.imports.len() + functions.len()) * (MAX_NAME + 1), pos)?;
            let imported = scope.imports.iter().any(|i| i.pos < pos && i.kind == ImportKind::Function && i.alias.eq_ignore_ascii_case(p.text));
            if simple && !imported && !functions.iter().any(|name| name.eq_ignore_ascii_case(&resolved)) {
                Some(join(b"", p.text, pos, &mut bytes)?)
            } else { Some(resolved) }
        } else if simple && lexical_magic(p.text) && !argument_label && trait_body
            && !p.text.eq_ignore_ascii_case(b"__NAMESPACE__") {
            None
        } else if simple && lexical_magic(p.text) && !argument_label {
            let literal: &[u8] = if p.text.eq_ignore_ascii_case(b"__NAMESPACE__") { scope.name }
                else if p.text.eq_ignore_ascii_case(b"__CLASS__") { class_scope.as_ref().map_or(b"".as_slice(), |c| c.name.as_slice()) }
                else if p.text.eq_ignore_ascii_case(b"__FUNCTION__") { function_scope.as_ref().map_or(b"".as_slice(), |f| f.name.as_slice()) }
                else if p.text.eq_ignore_ascii_case(b"__METHOD__") { function_scope.as_ref().map_or(b"".as_slice(), |f| f.method.as_deref().unwrap_or(f.name.as_slice())) }
                else { b"" }; // __TRAIT__: traits are outside the supported grammar.
            charge(&mut bytes, literal.len(), pos)?;
            let mut owned = Vec::new();
            owned.try_reserve_exact(literal.len()).map_err(|_| err(pos, "magic literal capacity"))?;
            owned.extend_from_slice(literal);
            push(&mut output, Planned::Literal(owned, pos), SOURCE_LIMIT + 1, pos)?;
            at = p.end;
            continue;
        } else if argument_label || matches!(following, K::Var(_)) {
            None // Named argument labels and property type positions retain their tokens.
        } else {
            // Imports are exact and case-sensitive. Only a plain, unimported
            // name can fall back to the global constant table at runtime.
            charge(&mut work, scope.imports.len() * (MAX_NAME + 1), pos)?;
            let imported = if simple {
                scope.imports.iter().find(|i| i.kind == ImportKind::Constant && i.pos < pos && i.alias == p.text)
            } else { None };
            if let Some(import) = imported {
                let name = join(b"", &import.target, pos, &mut bytes)?;
                if integer_constant(&name).is_some() || name.as_slice() == b"PHP_EOL" {
                    Some(name)
                } else {
                    push(&mut output, Planned::Constant(name, None, pos), SOURCE_LIMIT + 1, pos)?;
                    at = p.end;
                    continue;
                }
            } else if !simple {
                let name = resolve(scope, p, ImportKind::Constant, pos, &mut bytes, &mut work)?;
                if p.kind == Kind::Absolute && (integer_constant(&name).is_some() || name.as_slice() == b"PHP_EOL") {
                    Some(name)
                } else {
                    push(&mut output, Planned::Constant(name, None, pos), SOURCE_LIMIT + 1, pos)?;
                    at = p.end;
                    continue;
                }
            } else if SourceConstant::named(p.text).is_some()
                || (scope.name.is_empty() || !mutable_constants) && (integer_constant(p.text).is_some() || p.text == b"PHP_EOL") {
                None
            } else {
                let name = join(scope.name, p.text, pos, &mut bytes)?;
                let fallback = if scope.name.is_empty() { None } else { Some(join(b"", p.text, pos, &mut bytes)?) };
                push(&mut output, Planned::Constant(name, fallback, pos), SOURCE_LIMIT + 1, pos)?;
                at = p.end;
                continue;
            }
        };
        if class_literal {
            let name = resolved.ok_or_else(|| err(pos, "invalid class literal"))?;
            push(&mut output, Planned::Literal(name, pos), SOURCE_LIMIT + 1, pos)?;
            at = p.end + 2;
            continue;
        }
        if let Some(name) = resolved {
            if !declaration && following == K::Lp && name.eq_ignore_ascii_case(b"count") {
                push(&mut output, Planned::Original(Token { k: K::Count, pos }), SOURCE_LIMIT + 1, pos)?;
            } else if name == p.text && simple && matches!(t.k, K::Name(_)) {
                push(&mut output, Planned::Original(t), SOURCE_LIMIT + 1, pos)?;
            } else {
                push(&mut output, Planned::Name(name, pos), SOURCE_LIMIT + 1, pos)?;
            }
        } else {
            for &original in &tokens[at..p.end] {
                push(&mut output, Planned::Original(original), SOURCE_LIMIT + 1, pos)?;
            }
        }
        at = p.end;
    }
    Ok(output)
}
