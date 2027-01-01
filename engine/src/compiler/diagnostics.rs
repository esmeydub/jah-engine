//! Bounded second pass for rejected modules only. The relaxed token stream
//! cannot reach lowering or execution. Delimiters establish expression scopes.
mod composition;
mod declarations;
mod fields;
use super::{
    ident_more, tokenize, ByteString, CompileError, DeclarationDiagnostic, Token, K, SOURCE_LIMIT,
};
use K::*;
type Diagnostic = Option<(usize, DeclarationDiagnostic)>;
fn emit(pos: usize, parse: bool, text: &str) -> Diagnostic {
    Some((
        pos,
        DeclarationDiagnostic {
            active_file: true,
            parse,
            message: ByteString::from_bytes(text.as_bytes(), SOURCE_LIMIT).ok()?,
        },
    ))
}
pub(super) fn eval_statement_terminator(source: &[u8], offset: usize) -> Option<(usize, ByteString)> {
    let (tokens, _) = tokenize(source, false).ok()?;
    let cursor = tokens.iter().position(|token| token.pos == offset)?;
    let previous = tokens.get(cursor.checked_sub(1)?)?.k;
    let current = tokens[cursor].k;
    if !matches!(previous, Rs | Rp | Num(_) | Str(_, _) | Var(_) | True | False | Null) {
        return None;
    }
    let message = match current {
        Name(name) => format!("syntax error, unexpected identifier \"{}\"", std::str::from_utf8(name).ok()?),
        Rb => "syntax error, unexpected token \"}\"".to_owned(),
        Eof => "syntax error, unexpected end of file".to_owned(),
        _ => return None,
    };
    Some((offset, ByteString::from_bytes(message.as_bytes(), SOURCE_LIMIT).ok()?))
}

const MIX: &str = "Invalid indentation - tabs and spaces cannot be mixed";
pub(super) fn inspect(s: &[u8], error: &CompileError) -> Diagnostic {
    inspect_file(s,error,None)
}
pub(super) fn inspect_file(s:&[u8],error:&CompileError,path:Option<&std::path::Path>)->Diagnostic{
    if s.len() > 32768 {
        return None;
    }
    let quoted = |problem:&CompileError| match problem.message {
        "quoted interpolation offset" => emit(problem.offset,true,
            r#"syntax error, unexpected string content "", expecting "-" or identifier or variable or number"#),
        "double quoted interpolation offset" => emit(problem.offset,true,
            r#"syntax error, unexpected double-quote mark, expecting "-" or identifier or variable or number"#),
        _ => None,
    };
    if let Some(diagnostic) = quoted(error) { return Some(diagnostic); }
    let mut pos = error.offset;
    match error.message {
        "unterminated document literal"=>{
            let body=s[pos..].splitn(2,|b|*b==b'\n').nth(1)?;
            return emit(s.len(),true,if body.is_empty(){"syntax error, unexpected end of file"}else{r#"syntax error, unexpected end of file, expecting variable or heredoc end or "${" or "{$""#})
        }
        "mixed document closing indentation" => return emit(pos, true, MIX),
        "unterminated comment" => {
            return emit(
                pos,
                true,
                &format!(
                    "Unterminated comment starting line {}",
                    1 + s[..pos].iter().filter(|&&b| b == b'\n').count()
                ),
            )
        }
        "invalid numeric separator"
        | "expected radix digits"
        | "expected exponent digits"
        | "unsupported numeric literal" => {
            if error.message.starts_with("expected") {
                pos += 1
            } else if pos >= 2
                && s[pos - 2] == b'0'
                && matches!(s[pos - 1], b'b' | b'B' | b'x' | b'X' | b'o' | b'O')
            {
                pos -= 1
            } else if pos > 0 && matches!(s[pos - 1], b'e' | b'E') {
                pos -= 1
            }
            let len = s.get(pos..)?.iter().take_while(|&&b| ident_more(b)).count();
            if len > 0 && super::ident(s[pos]) {
                return emit(
                    pos,
                    true,
                    &format!(
                        "syntax error, unexpected identifier \"{}\"",
                        std::str::from_utf8(&s[pos..pos + len]).ok()?
                    ),
                );
            }
        }
        _ => {}
    }
    let (mut tokens, docs) = tokenize(s, true).ok()?;
    if error.message == "unsupported keyword" && !docs.is_empty() {
        if let Err(problem) = super::document::prepare_all(&docs) {
            if let Some(diagnostic) = quoted(&problem) { return Some(diagnostic); }
        }
    }
    if error.message == "invalid document body indentation" {
        let doc = docs.iter().rev().find(|d| d.origin <= pos)?;
        if s[doc.origin..].windows(2).any(|w| w == b"${") {
            return None;
        }
        if matches!(s.get(pos), Some(b' ' | b'\t')) {
            return emit(pos, true, MIX);
        }
        let interpolation = pos == doc.origin
            && doc.kind == super::LiteralKind::Heredoc
            && (s[pos..].starts_with(b"{$")
                || s.get(pos) == Some(&b'$') && s.get(pos + 1).is_some_and(|&c| super::ident(c)));
        let (offset, mut diagnostic) = emit(
            pos,
            true,
            &format!(
                "Invalid body indentation level (expecting an indentation level of at least {})",
                doc.indent.len()
            ),
        )?;
        diagnostic.active_file = !interpolation;
        return Some((offset, diagnostic));
    }
    if tokens.len() > 1024 {
        return None;
    }
    tokens.try_reserve(1).ok()?;
    tokens.insert(
        0,
        Token {
            k: Eof,
            pos: s.len(),
        },
    );
    let mut tree = Tree {
        s,
        t: &tokens,
        up: [0; 1026],
        pair: [0; 1026],
    };
    let mut open = 0;
    for i in 1..tokens.len() {
        tree.up[i] = open;
        match tree.k(i) {
            Lp | Ls | Lb => open = i,
            Rp | Rs | Rb => {
                if !matches!((tree.k(open), tree.k(i)), (Lp, Rp) | (Ls, Rs) | (Lb, Rb)) {
                    return None;
                }
                tree.pair[open] = i;
                tree.pair[i] = open;
                open = tree.up[open];
            }
            _ => {}
        }
    }
    if open != 0 {
        return None;
    }
    tree.declarations(path,error).or_else(||tree.check())
}
struct Tree<'a> {
    s: &'a [u8],
    t: &'a [Token<'a>],
    up: [usize; 1026],
    pair: [usize; 1026],
}
fn write(k: K<'_>) -> bool {
    matches!(k, Assign | Update(_) | CoalesceAssign | Inc | Dec)
}
fn modifier(k: K<'_>) -> bool {
    matches!(
        k,
        Public | Private | Protected | Static | Final | Abstract | Readonly
    )
}
fn reserved(n: &str) -> bool {
    matches!(
        n.to_ascii_lowercase().as_str(),
        "self"
            | "parent"
            | "static"
            | "bool"
            | "float"
            | "int"
            | "string"
            | "void"
            | "never"
            | "mixed"
            | "object"
            | "true"
            | "false"
            | "null"
            | "iterable"
    )
}
impl Tree<'_> {
    fn k(&self, i: usize) -> K<'_> {
        self.t.get(i).map_or(Eof, |t| t.k)
    }
    fn pos(&self, i: usize) -> usize {
        self.t.get(i).map_or(self.s.len(), |t| t.pos)
    }
    fn name(&self, i: usize) -> &str {
        let tail = &self.s[self.pos(i)..];
        let len = tail
            .iter()
            .take_while(|&&b| ident_more(b) || b == b'$')
            .count();
        std::str::from_utf8(&tail[..len]).unwrap_or("")
    }
    fn is(&self, i: usize, n: &str) -> bool {
        self.name(i).eq_ignore_ascii_case(n)
    }
    fn fatal(&self, i: usize, text: &str) -> Diagnostic {
        // PHP attributes report compilation errors on the annotated declaration.
        let mut a = i;
        while a > 0 && a < self.t.len() {
            if self.attribute(a) {
                return emit(self.pos(self.pair[a] + 1), false, text);
            }
            if self.k(a) == Lb {
                break;
            }
            a = self.up[a];
        }
        emit(self.pos(i), false, text)
    }
    fn parse(&self, i: usize, text: &str) -> Diagnostic {
        emit(self.pos(i), true, text)
    }
    fn begin(&self, i: usize) -> usize {
        let mut j = i;
        while j > 1 && !matches!(self.k(j - 1), Semi | Lb | Rb) {
            j -= 1
        }
        j
    }
    fn header(&self, body: usize) -> usize {
        if body == 0 {
            return 0;
        }
        let mut j = body - 1;
        while j > 0 && !matches!(self.k(j), Semi | Lb | Rb | Assign) {
            if matches!(
                self.k(j),
                Function
                    | Fn
                    | Class
                    | Interface
                    | Finally
                    | While
                    | For
                    | Foreach
                    | Switch
                    | Do
                    | Try
                    | Catch
                    | If
                    | Else
                    | Match
            ) || self.is(j, "enum")
                || self.is(j, "trait")
            {
                return j;
            }
            j = if matches!(self.k(j), Rp | Rs) {
                self.pair[j] - 1
            } else {
                j - 1
            };
        }
        0
    }
    fn enclosing(&self, i: usize, filter: impl std::ops::Fn(usize) -> bool) -> usize {
        let mut j = self.up[i];
        while j != 0 {
            if self.k(j) == Lb && filter(self.header(j)) {
                return j;
            }
            j = self.up[j]
        }
        0
    }
    fn class(&self, i: usize) -> bool {
        matches!(self.k(i), Class | Interface) || self.is(i, "enum") || self.is(i, "trait")
    }
    fn attribute(&self, i: usize) -> bool {
        self.k(i) == Ls && self.s.get(self.pos(i)) == Some(&b'#')
    }
    fn check(&self) -> Diagnostic {
        for i in 1..self.t.len() - 1 {
            let k = self.k(i);
            let p = self.k(i - 1);
            let n = self.k(i + 1);
            let parent = self.up[i];
            if parent == 0
                && p == Function
                && matches!(
                    k,
                    Echo | Return
                        | If
                        | Foreach
                        | While
                        | Break
                        | Continue
                        | Print
                        | Class
                        | Interface
                        | For
                        | Switch
                )
            {
                return self.parse(
                    i,
                    &format!(
                        "syntax error, unexpected token \"{}\", expecting \"(\"",
                        self.name(i).to_ascii_lowercase()
                    ),
                );
            }
            if parent == 0
                && p == ConstKeyword
                && matches!(
                    k,
                    Echo | Return
                        | If
                        | Foreach
                        | While
                        | Break
                        | Continue
                        | Print
                        | Class
                        | Interface
                        | For
                        | Switch
                )
            {
                return self.parse(
                    i,
                    &format!(
                        "syntax error, unexpected token \"{}\", expecting identifier",
                        self.name(i).to_ascii_lowercase()
                    ),
                );
            }
            if self.is(i, "exit") || self.is(i, "die") {
                if self.enclosing(i, |h| self.class(h)) == 0 {
                    if p == Function {
                        return self.parse(
                            i,
                            "syntax error, unexpected token \"exit\", expecting \"(\"",
                        );
                    }
                    if p == ConstKeyword || self.is(i - 1, "goto") {
                        return self.parse(
                            i,
                            "syntax error, unexpected token \"exit\", expecting identifier",
                        );
                    }
                }
                if n == Colon && matches!(p, Eof | Semi | Lb) {
                    return self.parse(i, "syntax error, unexpected token \":\"");
                }
            }
            if self.is(i, "goto")
                && matches!(n, Name(_))
                && !self.is(i + 1, "die")
                && !self.is(i + 1, "exit")
                && self.k(i + 2) == Semi
            {
                if let Some(d) = self.jump(i) {
                    return Some(d);
                }
            }
            if matches!(k, Break | Continue)
                && !matches!(p, Member | Scope | NullsafeMember)
                && matches!(n, Semi | Num(_) | Var(_))
            {
                if let Some(d) = self.level(i) {
                    return Some(d);
                }
            }
            if k == Try && n == Lb && !matches!(self.k(self.pair[i + 1] + 1), Catch | Finally) {
                return self.fatal(i, "Cannot use try without catch or finally");
            }
            if k == Default
                && matches!(n, Colon | Arrow)
                && (parent + 1..i)
                    .any(|j| self.up[j] == parent && self.k(j) == Default && self.k(j + 1) == n)
            {
                return self.fatal(
                    i,
                    if n == Arrow {
                        "Match expressions may only contain one default arm"
                    } else {
                        "Switch statements may only contain one default clause"
                    },
                );
            }
            if parent==0 && self.is(i,"class_alias") && n==Lp && self.k(i+3)==Comma &&
                matches!(p,Eof|Rb|Semi) && !(1..i).any(|j|self.up[j]==0 && matches!(self.k(j),Echo|Print|InlineText(_))) {
                if let (Str(from,_),Str(to,_))=(self.k(i+2),self.k(i+4)) {
                    if let (Ok(original),Ok(alias))=(std::str::from_utf8(from),std::str::from_utf8(to)) {
                        if reserved(alias) && (original.eq_ignore_ascii_case("stdClass") ||
                            (1..i).any(|j|self.up[j]==0 && self.class(j) && self.is(j+1,original))) {
                            return self.fatal(i,&format!("Cannot use \"{alias}\" as a class alias as it is reserved"))
                        }
                    }
                }
            }
            if k==Static && matches!(n,Var(_)) && parent>2 && self.k(parent-1)==Rp {
                let open=self.pair[parent-1];
                if open>0 && self.k(open-1)==Use && (open+1..parent-1).any(|j|self.k(j)==n) {
                    return self.fatal(i,&format!("Duplicate declaration of static variable {}",self.name(i+1)))
                }
            }
            if self.is(i, "declare") && n == Lp && self.is(i + 2, "strict_types") {
                if (1..i).any(|j| {
                    self.up[j] == 0 && !(self.is(j, "declare") || matches!(self.k(j), Semi | Lp))
                }) {
                    return self.fatal(
                        i,
                        "strict_types declaration must be the very first statement in the script",
                    );
                }
                if self.k(self.pair[i + 1] + 1) != Semi {
                    return self.fatal(i, "strict_types declaration must not use block mode");
                }
            }
            if k == Question
                && self.is(i + 1, "mixed")
                && matches!(self.k(i + 2), Var(_) | Lb | Semi)
            {
                return self.fatal(
                    i,
                    "Type mixed cannot be marked as nullable since mixed already includes null",
                );
            }
            if p == New && k == Namespace && n == Scope {
                return self.parse(
                    i,
                    "syntax error, unexpected token \"namespace\", expecting \":\"",
                );
            }
            if k == Namespace
                && n != NamespaceSeparator
                && matches!(p, Eof | Semi | Rb | Lb | InlineText(_))
                && n != As
            {
                if n == Namespace && self.k(i + 2) == Semi {
                    return self.fatal(
                        i,
                        &format!("Cannot use '{}' as namespace name", self.name(i + 1)),
                    );
                }
                if let Some(b) = (i + 1..self.t.len()).find(|&x| matches!(self.k(x), Lb | Semi)) {
                    if self.k(b) == Lb
                        && !self.is(self.pair[b] + 1, "__halt_compiler")
                        && parent == 0
                        && !matches!(self.k(self.pair[b] + 1), Namespace | Semi | Eof)
                    {
                        return self.fatal(
                            self.pair[b] + 1,
                            "No code may exist outside of namespace {}",
                        );
                    }
                }

                let old =
                    (1..i).find(|&j| self.k(j) == Namespace && self.k(j + 1) != NamespaceSeparator);
                if let Some(j) = old {
                    let style = |a| {
                        (a..self.t.len())
                            .map(|x| self.k(x))
                            .find(|x| matches!(x, Lb | Semi))
                    };
                    if style(i) != style(j) {
                        return self.fatal(i,"Cannot mix bracketed namespace declarations with unbracketed namespace declarations");
                    }
                    if parent != 0 {
                        return self.fatal(i, "Namespace declarations cannot be nested");
                    }
                } else if (1..i).any(|x| self.k(x) != Semi) && !self.is(1, "declare") {
                    return self.fatal(i,"Namespace declaration statement has to be the very first statement or after any declare call in the script");
                }
            }
            if k == Lp && self.k(i + 2) == Rp {
                if self.is(i + 1, "real") {
                    return self.parse(i, "The (real) cast has been removed, use (float) instead");
                }
                if k == Lp && n == Unset {
                    return self.fatal(i, "The (unset) cast is no longer supported");
                }
            }
            if self.attribute(i) && matches!(n, Var(_)) {
                return self.parse(
                    i,
                    &format!("syntax error, unexpected variable \"{}\"", self.name(i + 1)),
                );
            }
            if k == Use && n != Lp && (parent == 0 || self.namespace_body(parent)) {
                if let Some(d) = self.import(i).or_else(|| self.names(i)) {
                    return Some(d);
                }
            }
            if k == New && matches!(n, Name(_)) {
                match self.k(i+2){
 Scope if matches!(self.k(i+3),Name(_))=>return self.parse(i+3,&format!("syntax error, unexpected identifier \"{}\", expecting variable or \"$\"",self.name(i+3))),
 Member=>return self.parse(i+2,if p==Echo{"syntax error, unexpected token \"->\", expecting \",\" or \";\""}else{"syntax error, unexpected token \"->\""}),
 Ls=>return self.parse(i+2,"syntax error, unexpected token \"[\", expecting \",\" or \";\""),
 _=>{}
 }
            }
            if modifier(k) && !modifier(p) {
                if let Some(d) = self.modifiers(i) {
                    return Some(d);
                }
            }
            if self.class(i)
                && !matches!(p, Scope | Member | NullsafeMember | Function | ConstKeyword)
                && matches!(n, Name(_) | Lb | Implements | Extends)
            {
                if let Some(d) = self.declaration(i) {
                    return Some(d);
                }
            }
            if k == ConstKeyword && n == Class && parent != 0 {
                return self.fatal(i,"A class constant must not be called 'class'; it is reserved for class name fetching");
            }
            if k == Lp {
                if let Some(d) = self.arguments(i) {
                    return Some(d);
                }
            }
            if k == Ls && !self.attribute(i) || k == Lp && matches!(p, List | Array) {
                if let Some(d) = self.array(i) {
                    return Some(d);
                }
            }
            if matches!(k, Var(_) | NullsafeMember | Rp) {
                if let Some(d) = self.place(i) {
                    return Some(d);
                }
            }
            if self.is(i, "yield") && !matches!(p, Member | Scope | Function | NullsafeMember) {
                let h = self.header(self.enclosing(i, |x| self.k(x) == Function));
                if h == 0
                    && self.enclosing(i, |x| self.class(x)) == 0
                    && !(1..i).any(|j| self.k(j) == Fn)
                {
                    return self.fatal(
                        i,
                        "The \"yield\" expression can only be used inside a function",
                    );
                }
                if self.k(h + 1) == Amp && self.is(i + 1, "from") {
                    return self.fatal(
                        i,
                        "Cannot use \"yield from\" inside a by-reference generator",
                    );
                }
            }
        }
        None
    }

    fn loop_scope(&self, h: usize) -> bool {
        matches!(self.k(h), While | Do | For | Foreach | Switch)
    }
    fn jump(&self, i: usize) -> Diagnostic {
        let scope = |j| self.enclosing(j, |h| self.k(h) == Function);
        let label = (1..self.t.len()).find(|&j| {
            self.name(j) == self.name(i + 1)
                && self.k(j + 1) == Colon
                && matches!(self.k(j - 1), Semi | Lb | Rb | Eof | Colon)
                && scope(i) == scope(j)
        });
        let Some(j) = label else {
            return self.fatal(
                i,
                &format!("'goto' to undefined label '{}'", self.name(i + 1)),
            );
        };
        let inside = |a, b| a < b && b < self.pair[a];
        let fin = |a| self.enclosing(a, |h| self.k(h) == Finally);
        if fin(i) != 0 && !inside(fin(i), j) {
            return self.fatal(i, "jump out of a finally block is disallowed");
        }
        if fin(j) != 0 && !inside(fin(j), i) {
            return self.fatal(i, "jump into a finally block is disallowed");
        }
        let target = self.enclosing(j, |h| self.loop_scope(h));
        if target != 0 && !inside(target, i) {
            return self.fatal(i, "'goto' into loop or switch statement is disallowed");
        }
        None
    }
    fn level(&self, i: usize) -> Diagnostic {
        let op = if self.k(i) == Break {
            "break"
        } else {
            "continue"
        };
        let count = match self.k(i + 1) {
            Semi => 1,
            Num(_) => self.name(i + 1).parse::<usize>().ok()?,
            _ => {
                return self.fatal(
                    i,
                    &format!("'{op}' operator with non-integer operand is no longer supported"),
                )
            }
        };
        if count == 0 {
            return self.fatal(
                i,
                &format!("'{op}' operator accepts only positive integers"),
            );
        }
        let mut depth = 0;
        let mut a = self.up[i];
        while a != 0 {
            let h = self.header(a);
            if self.k(h) == Function {
                break;
            }
            if self.k(h) == Finally {
                return self.fatal(i, "jump out of a finally block is disallowed");
            }
            if self.loop_scope(h) {
                depth += 1;
                if depth == count {
                    return None;
                }
            }
            a = self.up[a]
        }
        if depth == 0 && count == 1 {
            return self.fatal(i, &format!("'{op}' not in the 'loop' or 'switch' context"));
        }
        self.fatal(i, &format!("Cannot '{op}' {count} levels"))
    }
    fn import(&self, i: usize) -> Diagnostic {
        let typed = matches!(self.k(i + 1), Function | ConstKeyword);
        for j in i + 1..self.t.len() {
            match self.k(j) {
                Semi => break,
                Lb => {
                    if self.k(j - 1) != NamespaceSeparator {
                        return None;
                    }
                    for x in j + 1..=self.pair[j] {
                        if x == j + 1 && matches!(self.k(x), Comma | Rb) {
                            let symbol = if self.k(x) == Comma { "," } else { "}" };
                            let extra = if typed {
                                ""
                            } else {
                                " or \"function\" or \"const\""
                            };
                            return self.parse(x,&format!("syntax error, unexpected token \"{symbol}\", expecting identifier or namespaced name{extra}"));
                        }
                        if self.k(x) == Comma && self.k(x - 1) == Comma {
                            return self
                                .parse(x, "syntax error, unexpected token \",\", expecting \"}\"");
                        }
                    }
                    break;
                }
                As if !typed && reserved(self.name(j + 1)) => {
                    let name = self.name(j + 1);
                    let path = std::str::from_utf8(&self.s[self.pos(i + 1)..self.pos(j)])
                        .ok()?
                        .trim()
                        .trim_start_matches('\\');
                    return self.fatal(
                        i,
                        &format!(
                            "Cannot use {path} as {name} because '{name}' is a special class name"
                        ),
                    );
                }
                _ => {}
            }
        }
        None
    }
    fn modifiers(&self, i: usize) -> Diagnostic {
        let mut j = i;
        while modifier(self.k(j)) {
            let k = self.k(j);
            let access = |a| matches!(a, Private | Public | Protected);
            if access(k) && self.k(j + 1) == Lp && self.is(j + 2, "set") && self.k(j + 3) == Rp {
                return None;
            }
            if (i..j).any(|x| self.k(x) == k || access(k) && access(self.k(x))) {
                let kind = if access(k) {
                    "access type".to_owned()
                } else {
                    self.name(j).to_ascii_lowercase()
                };
                return self.fatal(j, &format!("Multiple {kind} modifiers are not allowed"));
            }
            j += 1;
        }
        let has = |k| (i..j).any(|x| self.k(x) == k);
        if has(Readonly) && self.class(j) && self.k(j) != Class {
            return self.parse(j,&format!("syntax error, unexpected token \"{}\", expecting \"abstract\" or \"final\" or \"readonly\" or \"class\"",self.name(j).to_ascii_lowercase()));
        }
        if self.k(j) == Class {
            if self.k(i - 1) == New && (has(Final) || has(Abstract)) {
                return self.fatal(
                    j,
                    &format!(
                        "Cannot use the {} modifier on an anonymous class",
                        if has(Final) { "final" } else { "abstract" }
                    ),
                );
            }
            if has(Final) && has(Abstract) {
                return self.fatal(j, "Cannot use the final modifier on an abstract class");
            }
        }
        if self.k(i - 1) == As && self.k(j) == Semi {
            if has(Readonly) {
                return self.fatal(i, "Cannot use the readonly modifier on a method");
            }
            if has(Static) || has(Abstract) {
                let start = self.begin(self.up[i]);
                return self.fatal(
                    if self.k(start) == Use { start } else { i },
                    &format!(
                        "Cannot use \"{}\" as method modifier in trait alias",
                        self.name(i)
                    ),
                );
            }
        }
        None
    }
    fn attrs(&self, i: usize, name: &str) -> usize {
        let mut j = i;
        let mut count = 0;
        while j > 1 {
            if modifier(self.k(j - 1)) {
                j -= 1;
                continue;
            }
            if self.k(j - 1) != Rs || !self.attribute(self.pair[j - 1]) {
                break;
            }
            j = self.pair[j - 1];
            count += (j + 1..self.pair[j])
                .filter(|&a| {
                    self.up[a] == j
                        && self.is(a, name)
                        && matches!(self.k(a - 1), Ls | Comma | NamespaceSeparator)
                })
                .count();
        }
        count
    }
    fn has_mod(&self, i: usize, k: K<'_>) -> bool {
        (1..i)
            .rev()
            .take_while(|&j| modifier(self.k(j)))
            .any(|j| self.k(j) == k)
    }
    fn definition(&self, i: usize) -> Option<usize> {
        (1..i).find(|&x| self.class(x) && self.is(x + 1, self.name(i)) && self.k(x - 1) != Scope)
    }
    fn declaration(&self, i: usize) -> Diagnostic {
        let body = (i + 1..self.t.len()).find(|&x| matches!(self.k(x), Lb | Semi))?;
        if self.k(body) != Lb || matches!(self.k(i + 1), Extends | Implements) {
            return None;
        }
        let end = self.pair[body];
        if let Some(issue)=self.field_errors(i,body){return Some(issue)}
        let kind = if self.is(i, "enum") {
            "Enum"
        } else if self.is(i, "trait") {
            "Trait"
        } else if self.k(i) == Interface {
            "Interface"
        } else {
            "Class"
        };
        let en = kind == "Enum";
        let backed = en && self.k(i + 2) == Colon;
        let name = if self.k(i + 1) == Lb {
            "class@anonymous"
        } else {
            self.name(i + 1)
        };
        if reserved(name) && (kind == "Class" || matches!(name, "self" | "parent" | "static")) {
            return self.fatal(
                i,
                &format!(
                    "Cannot use \"{name}\" as a {} name as it is reserved",
                    kind.to_lowercase()
                ),
            );
        }
        if self.attrs(i, "AllowDynamicProperties") > 0
            && (kind != "Class" || self.has_mod(i, Readonly))
        {
            let target = if kind == "Class" {
                "readonly class".to_string()
            } else {
                kind.to_lowercase()
            };
            return self.fatal(
                i,
                &format!("Cannot apply #[AllowDynamicProperties] to {target} {name}"),
            );
        }
        if self.attrs(i, "ReturnTypeWillChange") > 0 {
            return self.fatal(
                i,
                "Attribute \"ReturnTypeWillChange\" cannot target class (allowed targets: method)",
            );
        }
        if self.attrs(i, "Attribute") > 1 {
            return self.fatal(i, "Attribute \"Attribute\" must not be repeated");
        }
        if backed {
            let ty = self.name(i + 3);
            if !self.is(i + 3, "int") && !self.is(i + 3, "string") || self.k(i + 4) == BitOr {
                let label = if self.k(i + 4) == BitOr
                    && ((self.is(i + 3, "int") && self.is(i + 5, "string"))
                        || (self.is(i + 3, "string") && self.is(i + 5, "int")))
                {
                    "string|int"
                } else {
                    ty
                };
                return self.fatal(
                    i,
                    &format!("Enum backing type must be int or string, {label} given"),
                );
            }
        }
        let mut implements = false;
        for j in i + 2..body {
            if matches!(self.k(j), Extends | Implements) {
                if kind == "Trait" {
                    return self.parse(
                        j,
                        &format!(
                            "syntax error, unexpected token \"{}\", expecting \"{{\"",
                            self.name(j)
                        ),
                    );
                }
                implements = kind == "Interface" || self.k(j) == Implements;
            }
            if !matches!(self.k(j - 1), Extends | Implements | Comma)
                || self.k(j + 1) == NamespaceSeparator
            {
                continue;
            }
            let base = self.name(j);
            if base.is_empty() || base.eq_ignore_ascii_case(name) {
                continue;
            }
            if reserved(base) {
                return self.fatal(
                    i,
                    &format!(
                        "Cannot use \"{base}\" as {} name, as it is reserved",
                        if implements { "interface" } else { "class" }
                    ),
                );
            }
            let def = self.definition(j);
            if implements {
                if en && !backed && self.is(j, "BackedEnum") {
                    return self.fatal(
                        i,
                        &format!("Non-backed enum {name} cannot implement interface BackedEnum"),
                    );
                }
                if en && (self.is(j, "UnitEnum") || backed && self.is(j, "BackedEnum"))
                    || (i + 2..j).any(|x| {
                        self.is(x, base) && matches!(self.k(x - 1), Implements | Extends | Comma)
                    })
                {
                    return self.fatal(i,&format!("{kind} {name} cannot implement previously implemented interface {base}"));
                }
                if !en && (self.is(j, "UnitEnum") || self.is(j, "BackedEnum")) {
                    return self.fatal(
                        i,
                        &format!("Non-enum class {name} cannot implement interface {base}"),
                    );
                }
                if def.is_some_and(|x| self.k(x) != Interface) || self.is(j, "Exception") {
                    return self.fatal(
                        i,
                        &format!("{name} cannot implement {base} - it is not an interface"),
                    );
                }
                if self.is(j, "IteratorAggregate") && (i + 2..body).any(|a| self.is(a, "Iterator"))
                {
                    return self.fatal(i,&format!("Class {name} cannot implement both Iterator and IteratorAggregate at the same time"));
                }
            } else if self.k(j - 1) == Extends {
                if def.is_some_and(|x| self.has_mod(x, Final) || self.is(x, "enum"))
                    || self.is(j, "Generator")
                    || self.is(j, "WeakReference")
                {
                    return self
                        .fatal(i, &format!("Class {name} cannot extend final class {base}"));
                }
                if let Some(x) = def {
                    if self.is(x, "trait") {
                        return self.fatal(i, &format!("Class {name} cannot extend trait {base}"));
                    }
                    let ro = |a| self.has_mod(a, Readonly);
                    if ro(i) != ro(x) {
                        return self.fatal(
                            i,
                            &format!(
                                "{} class {name} cannot extend {} class {base}",
                                if ro(i) { "Readonly" } else { "Non-readonly" },
                                if ro(x) { "readonly" } else { "non-readonly" }
                            ),
                        );
                    }
                }
            }
        }
        // Unrelated direct bases cannot contribute different declarations
        // for one inherited constant unless the child redeclares it.
        let mut inherited: Vec<(usize, usize)> = Vec::new();
        for base in i + 2..body {
            if !matches!(self.k(base - 1), Extends | Implements | Comma) {
                continue;
            }
            let Some(parent) = self.definition(base) else {
                continue;
            };
            let Some(open) = (parent + 2..i).find(|&p| self.k(p) == Lb) else {
                continue;
            };
            for c in open + 1..self.pair[open] {
                if self.up[c] != open
                    || self.k(c) != ConstKeyword
                    || self.has_mod(c, Private)
                    || self.k(c + 2) != Assign
                {
                    continue;
                }
                let key = self.name(c + 1);
                if (body + 1..end).any(|x| {
                    self.up[x] == body && self.k(x) == ConstKeyword && self.name(x + 1) == key
                }) {
                    continue;
                }
                if let Some(&(other, _)) = inherited
                    .iter()
                    .find(|&&(owner, x)| owner != parent && self.name(x) == key)
                {
                    return self.fatal(i,&format!("{kind} {name} inherits both {}::{key} and {}::{key}, which is ambiguous",self.name(other+1),self.name(parent+1)));
                }
                if inherited.len() == 256 {
                    return None;
                }
                inherited.try_reserve(1).ok()?;
                inherited.push((parent, c + 1));
            }
        }
        if let Some(d) = self.trait_methods(i, body) {
            return Some(d);
        }
        for j in body + 1..end {
            if self.up[j] != body {
                continue;
            }
            let k = self.k(j);
            if k == Use {
                if reserved(self.name(j + 1)) {
                    return self.fatal(
                        j,
                        &format!(
                            "Cannot use \"{}\" as trait name, as it is reserved",
                            self.name(j + 1)
                        ),
                    );
                }
                if let Some(x) = self.definition(j + 1) {
                    if !self.is(x, "trait") {
                        return self.fatal(
                            i,
                            &format!("{name} cannot use {} - it is not a trait", self.name(j + 1)),
                        );
                    }
                }
            }
            if k == Case && matches!(self.k(j - 1), Lb | Semi | Rb | Rs) {
                if !en {
                    return self.fatal(j, "Case can only be used in enums");
                }
                let case = self.name(j + 1);
                if backed && self.k(j + 2) == Semi {
                    return self.fatal(
                        j,
                        &format!("Case {case} of backed enum {name} must have a value"),
                    );
                }
                if !backed && self.k(j + 2) == Assign {
                    return self.fatal(
                        j,
                        &format!("Case {case} of non-backed enum {name} must not have a value"),
                    );
                }
            }
            if let Var(_) = k {
                if (self.begin(j)..j).any(|a| self.k(a) == Case && self.k(a + 2) == Assign) {
                    return self.fatal(j, "Constant expression contains invalid operations");
                }
                let var = self.name(j);
                if en {
                    return self.fatal(j, &format!("Enum {name} cannot include properties"));
                }
                if (body + 1..j).any(|a| self.up[a] == body && self.k(a) == k) {
                    return self.fatal(j, &format!("Cannot redeclare {name}::{var}"));
                }
                if ["callable", "void", "never"]
                    .iter()
                    .any(|n| self.is(j - 1, n))
                {
                    let q = if self.k(j - 2) == Question { "?" } else { "" };
                    return self.fatal(
                        j,
                        &format!(
                            "Property {name}::{var} cannot have type {q}{}",
                            self.name(j - 1)
                        ),
                    );
                }
                if self.attrs(j - 1, "ReturnTypeWillChange") > 0 {
                    return self.fatal(j,"Attribute \"ReturnTypeWillChange\" cannot target property (allowed targets: method)");
                }
            }
            if k != Function {
                continue;
            }
            let m = j + 1 + usize::from(self.k(j + 1) == Amp);
            let method = self.name(m);
            if method.is_empty() {
                continue;
            }
            if en {
                if let Some(magic) = [
                    "__construct",
                    "__destruct",
                    "__clone",
                    "__debugInfo",
                    "__get",
                    "__isset",
                    "__serialize",
                    "__set",
                    "__set_state",
                    "__sleep",
                    "__toString",
                    "__unserialize",
                    "__unset",
                    "__wakeup",
                ]
                .iter()
                .find(|s| self.is(m, s))
                {
                    return self.fatal(
                        i,
                        &format!("Enum {name} cannot include magic method {magic}"),
                    );
                }
                if self.is(m, "cases") || backed && (self.is(m, "from") || self.is(m, "tryFrom")) {
                    return self.fatal(i, &format!("Cannot redeclare {name}::{method}()"));
                }
            }
            if kind == "Interface" && self.has_mod(j, Final) {
                return self.fatal(
                    j,
                    &format!("Interface method {name}::{method}() must not be final"),
                );
            }
            if (body + 1..j)
                .any(|a| self.up[a] == body && self.k(a) == Function && self.is(a + 1, method))
            {
                return self.fatal(j, &format!("Cannot redeclare {name}::{method}()"));
            }
            if kind != "Trait" && self.attrs(j, "Override") > 0 {
                let mut found = (body + 1..end).any(|a| {
                    if self.up[a] != body || self.k(a) != Use {
                        return false;
                    }
                    let Some(t) = self.definition(a + 1) else {
                        return true;
                    };
                    if self.k(t + 2) != Lb {
                        return true;
                    }
                    (t + 3..self.pair[t + 2]).any(|x| {
                        self.k(x) == Function && self.has_mod(x, Abstract) && self.is(x + 1, method)
                    })
                });
                for a in i + 2..body {
                    if !matches!(self.k(a - 1), Extends | Implements | Comma) {
                        continue;
                    }
                    let Some(x) = self.definition(a) else {
                        found = true;
                        break;
                    };
                    let b = (x + 1..i).find(|&r| self.k(r) == Lb)?;
                    if (b + 1..self.pair[b]).any(|r| {
                        self.up[r] == b
                            && self.k(r) == Function
                            && self.is(r + 1, method)
                            && !self.has_mod(r, Private)
                    }) {
                        found = true
                    }
                    if (x + 1..b).any(|r| matches!(self.k(r), Extends | Implements)) {
                        found = true
                    }
                }
                if !found {
                    return self.fatal(j,&format!("{name}::{method}() has #[\\Override] attribute, but no matching parent method exists"));
                }
            }
        }
        None
    }

    fn arguments(&self, i: usize) -> Diagnostic {
        let p = self.k(i - 1);
        let end = self.pair[i];
        let func = (i.saturating_sub(3)..i).rev().find(|&j| {
            self.k(j) == Function && (j + 1..i).all(|a| matches!(self.k(a), Name(_) | Amp))
        });
        let params = func.is_some() || p == Fn;
        let capture = p == Use;
        let attr = self.attribute(self.up[i]);
        let outer = self.up[i];
        if p == Isset
            && (matches!(self.k(i + 1), Num(_))
                || matches!(self.k(i + 1), Name(_))
                    && self.k(i + 2) == Lp
                    && self.pair[i + 2] + 1 == end)
        {
            return self.fatal(i,"Cannot use isset() on the result of an expression (you can use \"null !== expression\" instead)");
        }
        if let Some(h) = func {
            if self.attrs(h, "Attribute") > 0 && self.up[h] == 0 {
                return self.fatal(
                    h,
                    "Attribute \"Attribute\" cannot target function (allowed targets: class)",
                );
            }
            if self.attrs(h, "ReturnTypeWillChange") > 0 && self.up[h] == 0 {
                return self.fatal(h,"Attribute \"ReturnTypeWillChange\" cannot target function (allowed targets: method)");
            }
            if self.k(end + 1) == Colon {
                if let Some(b) = (end + 2..self.t.len()).find(|&j| matches!(self.k(j), Semi | Lb)) {
                    if let Some(d) = self.return_union(end + 2, b) {
                        return Some(d);
                    }
                }
                if let Some(b) = (end + 2..self.t.len()).find(|&j| matches!(self.k(j), Semi | Lb)) {
                    if self.k(b) == Lb
                        && (b + 1..self.pair[b]).any(|a| self.is(a, "yield"))
                        && !(b + 1..self.pair[b]).any(|a| matches!(self.k(a), Function | Fn))
                        && !(end + 2..b).any(|x| {
                            [
                                "iterable",
                                "mixed",
                                "object",
                                "Generator",
                                "Traversable",
                                "Iterator",
                            ]
                            .iter()
                            .any(|n| self.is(x, n))
                        })
                    {
                        let ty = std::str::from_utf8(&self.s[self.pos(end + 2)..self.pos(b)])
                            .ok()?
                            .split_whitespace()
                            .collect::<String>();
                        return self.fatal(h,&format!("Generator return type must be a supertype of Generator, {ty} given"));
                    }
                }
            }
        }
        if !params && !capture && !matches!(p, Name(_) | Var(_) | Rp | Rs | Count | Class) {
            return None;
        }
        if !params && self.k(i + 1) == Ellipsis && end == i + 2 {
            if i >= 2 && self.k(i - 2) == New {
                return self.fatal(i, "Cannot create Closure for new expression");
            }
            if (self.begin(i)..i).any(|a| self.k(a) == NullsafeMember && self.up[a] == outer) {
                return self.fatal(i, "Cannot combine nullsafe operator with Closure creation");
            }
            if self.attribute(outer) || self.attribute(self.up[outer]) {
                let attr = if self.attribute(outer) {
                    outer
                } else {
                    self.up[outer]
                };
                return self.fatal(
                    self.pair[attr] + 1,
                    "Cannot create Closure as attribute argument",
                );
            }
            return None;
        }
        let mut named = false;
        let mut unpack = false;
        let mut start = i + 1;
        for j in i + 1..=end {
            if self.up[j] != i || !matches!(self.k(j), Comma | Rp) {
                continue;
            }
            if j == start {
                if j != end && !params {
                    return self.parse(
                        j,
                        if start == i + 1 {
                            "syntax error, unexpected token \",\""
                        } else {
                            "syntax error, unexpected token \",\", expecting \")\""
                        },
                    );
                }
                break;
            }
            if params || capture {
                let var = (start..j).find(|&x| self.up[x] == i && matches!(self.k(x), Var(_)))?;
                let name = self.name(var);
                if name == "$this" {
                    return self.fatal(
                        var,
                        if capture {
                            "Cannot use $this as lexical variable"
                        } else {
                            "Cannot use $this as parameter"
                        },
                    );
                }
                if (i + 1..start).any(|x| self.up[x] == i && self.k(x) == self.k(var)) {
                    return self.fatal(
                        var,
                        &if capture {
                            format!("Cannot use variable {name} twice")
                        } else {
                            format!("Redefinition of parameter {name}")
                        },
                    );
                }
                if capture {
                    if let Var(v) = self.k(var) {
                        if super::special_variable(v) {
                            return self.fatal(var, "Cannot use auto-global as lexical variable");
                        }
                    }
                    if i >= 2
                        && self.k(i - 2) == Rp
                        && (self.pair[i - 2] + 1..i - 2).any(|x| self.k(x) == self.k(var))
                    {
                        return self.fatal(
                            var,
                            &format!("Cannot use lexical variable {name} as a parameter name"),
                        );
                    }
                }
                if matches!(self.k(var + 1), Name(_)) {
                    return self.parse(
                        var + 1,
                        &format!(
                            "syntax error, unexpected identifier \"{}\", expecting \")\"",
                            self.name(var + 1)
                        ),
                    );
                }
                let rest = self.k(var - 1) == Ellipsis;
                if rest && self.k(var + 1) == Assign {
                    return self.fatal(var, "Variadic parameter cannot have a default value");
                }
                if rest && j + 1 < end {
                    return self.fatal(var, "Only the last parameter can be variadic");
                }
                if (start..var)
                    .any(|a| matches!(self.k(a), Public | Private | Protected | Readonly))
                {
                    if (start..var).any(|a| self.k(a) == Static) {
                        return self.fatal(var, "Cannot use the static modifier on a parameter");
                    }
                    if !self.is(i - 1, "__construct") || !self.class(self.header(outer)) {
                        return self.fatal(
                            var,
                            "Cannot declare promoted property outside a constructor",
                        );
                    }
                    if self.k(end + 1) == Semi {
                        return self.fatal(
                            var,
                            "Cannot declare promoted property in an abstract constructor",
                        );
                    }
                    if rest {
                        return self.fatal(var, "Cannot declare variadic promoted property");
                    }
                    if (outer + 1..i).any(|a| self.up[a] == outer && self.k(a) == self.k(var)) {
                        return self.fatal(
                            var,
                            &format!(
                                "Cannot redeclare {}::{name}",
                                self.name(self.header(outer) + 1)
                            ),
                        );
                    }
                    if self.k(var + 1) == Assign
                        && self.k(var + 2) == Null
                        && matches!(self.k(var - 1), Name(_))
                        && self.k(var - 2) != Question
                        && !self.is(var - 1, "mixed")
                    {
                        return self.fatal(
                            var,
                            &format!(
                                "Cannot use null as default value for parameter {name} of type {}",
                                self.name(var - 1)
                            ),
                        );
                    }
                }
            } else if self.k(start) == Ellipsis {
                if attr {
                    return self.fatal(i, "Cannot use unpacking in attribute argument list");
                }
                if named {
                    return self
                        .fatal(start, "Cannot use argument unpacking after named arguments");
                }
                unpack = true
            } else if self.k(start + 1) == Colon
                && self
                    .name(start)
                    .as_bytes()
                    .first()
                    .is_some_and(|&b| super::ident(b))
            {
                named = true
            } else if named {
                return self.fatal(start, "Cannot use positional argument after named argument");
            } else if unpack {
                return self.fatal(
                    start,
                    "Cannot use positional argument after argument unpacking",
                );
            }
            start = j + 1
        }
        None
    }
    fn destructure(&self, i: usize) -> bool {
        i > 0
            && (self.k(i) == Ls || self.k(i) == Lp && self.k(i - 1) == List)
            && (self.k(self.pair[i] + 1) == Assign
                || self.k(i - 1) == As
                || self.k(i) == Lp && i >= 2 && self.k(i - 2) == As)
    }
    fn array(&self, i: usize) -> Diagnostic {
        let prev = self.k(i - 1);
        let end = self.pair[i];
        let after = self.k(end + 1);
        let outer = self.up[i];
        let list = prev == List;
        if self.k(i) == Ls
            && (matches!(prev, Var(_) | Rs | Rp | Str(..))
                || matches!(prev, Name(_) | Array | List)
                    && i >= 2
                    && matches!(self.k(i - 2), Member | NullsafeMember | Scope))
        {
            if end != i + 1 {
                return None;
            }
            let mut e = end;
            while self.k(e + 1) == Ls {
                e = self.pair[e + 1]
            }
            if write(self.k(e + 1))
                || matches!(self.k(e + 1), Member | NullsafeMember)
                || prev == Var(b"GLOBALS") && after == Assign
            {
                return None;
            }
            if outer != 0 && self.k(outer - 1) == Unset {
                return self.fatal(i, "Cannot use [] for unsetting");
            }
            if self.destructure(outer) || matches!(self.k(i.saturating_sub(2)), As | Amp) {
                return None;
            }
            // Append is legal in reference and write contexts. Leave dynamic argument
            // binding and chained dimension fetches to the regular frontend.
            let h = self.header(self.enclosing(i, |x| self.k(x) == Function));
            if h != 0 && self.k(h + 1) == Amp {
                return None;
            }
            if matches!(self.k(i.saturating_sub(2)), Inc | Dec) {
                return None;
            }
            if outer > 0
                && self.k(outer - 1) == Foreach
                && (outer + 1..i).any(|x| self.up[x] == outer && self.k(x) == As)
            {
                return None;
            }
            if outer > 0 && self.k(outer) == Lp && matches!(self.k(outer - 1), Name(_) | Var(_)) {
                if e != end
                    || outer >= 2 && matches!(self.k(outer - 2), Member | Scope | NullsafeMember)
                {
                    return None;
                }
                let f = (1..self.t.len()).find(|&a| {
                    self.k(a) == Function
                        && self.is(a + 1, self.name(outer - 1))
                        && self.k(a + 2) == Lp
                })?;
                if (f + 3..self.pair[f + 2]).any(|a| self.k(a) == Amp) {
                    return None;
                }
            }
            return self.fatal(i, "Cannot use [] for reading");
        }
        let target = self.destructure(i);
        if list && after == Arrow {
            return self.fatal(i, "Cannot use list as key element");
        }
        if list && !target && after == Rp && outer != 0 && matches!(self.k(outer - 1), Name(_)) {
            return self.parse(
                end + 1,
                "syntax error, unexpected token \")\", expecting \"=\"",
            );
        }
        if !target && after == Ls && write(self.k(self.pair[end + 1] + 1)) {
            return self.fatal(i, "Cannot use temporary expression in write context");
        }
        let mut keyed = None;
        let mut hole = None;
        let mut start = i + 1;
        for j in i + 1..=end {
            if self.up[j] != i || !matches!(self.k(j), Comma | Rp | Rs) {
                continue;
            }
            if start == j {
                if j != end {
                    hole = Some(j)
                }
            } else {
                let key = (start..j).find(|&a| self.up[a] == i && self.k(a) == Arrow);
                if target {
                    let v = key.map_or(start, |a| a + 1);
                    if keyed.is_some_and(|k| k != key.is_some()) {
                        return self.fatal(
                            i + 1,
                            "Cannot mix keyed and unkeyed array entries in assignments",
                        );
                    }
                    if self.k(v) == Ellipsis {
                        return self.fatal(v, "Spread operator is not supported in assignments");
                    }
                    if self.k(v) == Array {
                        return self.fatal(v, "Cannot assign to array(), use [] instead");
                    }
                    if list && self.k(v) == Ls || !list && self.k(v) == List {
                        return self.fatal(v, "Cannot mix [] and list()");
                    }
                    if matches!(self.k(v), Num(_) | Str(..))
                        || (v..j).any(|a| self.up[a] == i && self.k(a) == NullsafeMember)
                    {
                        return self.fatal(v, "Assignments can only happen to writable values");
                    }
                    if self.k(v) == Amp && matches!(self.k(end + 2), Ls | Array) {
                        return self.fatal(v, "Cannot assign reference to non referenceable value");
                    }
                } else if self.k(start) == List && !self.destructure(outer) {
                    return self.fatal(start, "Cannot use list() as standalone expression");
                }
                keyed = Some(key.is_some());
            }
            start = j + 1;
        }
        if target && keyed.is_none() {
            return self.fatal(i, "Cannot use empty list");
        }
        if let Some(a) = hole {
            if target && keyed == Some(true) {
                return self.fatal(
                    a,
                    "Cannot use empty array entries in keyed array assignment",
                );
            }
            if !target && !self.destructure(outer) {
                return self.fatal(
                    if a > i + 1 { a - 1 } else { a },
                    "Cannot use empty array elements in arrays",
                );
            }
        }
        None
    }
    fn place(&self, i: usize) -> Diagnostic {
        let p = self.k(i - 1);
        let k = self.k(i);
        let n = self.k(i + 1);
        let parent = self.up[i];
        let unset = parent != 0 && self.k(parent - 1) == Unset;
        let bind = p == As || p == Amp && i >= 2 && self.k(i - 2) == As || self.destructure(parent);
        if matches!(k, Var(b"this" | b"GLOBALS")) && !matches!(n, Member | NullsafeMember | Scope) {
            if k == Var(b"this") {
                if n == Ls {
                    return None;
                }
                if p == Static {
                    return self.fatal(i, "Cannot use $this as static variable");
                }
                if self.is(i - 1, "global") {
                    return self.fatal(i, "Cannot use $this as global variable");
                }
                if unset {
                    return self.fatal(i, "Cannot unset $this");
                }
                if bind
                    || matches!(n, Assign | CoalesceAssign | Update(_))
                    || parent > 0 && self.k(parent - 1) == Catch
                {
                    return self.fatal(i, "Cannot re-assign $this");
                }
            } else {
                if n == Ls {
                    if self.k(i + 2) == Rs && write(self.k(i + 3)) {
                        return self.fatal(i, "Cannot append to $GLOBALS");
                    }
                    return None;
                }
                if bind || unset || write(n) || matches!(p, Inc | Dec) {
                    return self.fatal(
                        i,
                        "$GLOBALS can only be modified using the $GLOBALS[$name] = $value syntax",
                    );
                }
                if p == Amp {
                    return self.fatal(i, "Cannot acquire reference to $GLOBALS");
                }
            }
        }
        if k == Scope && matches!(n, Name(_) | Class) {
            let mut end = i + 2;
            if matches!(self.k(end), Member | Ls) {
                loop {
                    match self.k(end) {
                        Member => end += 2,
                        Ls if self.pair[end] > end => end = self.pair[end] + 1,
                        _ => break,
                    }
                }
                let mut start = i - 1;
                while start > 0 && self.k(start - 1) == NamespaceSeparator {
                    start = start.saturating_sub(2);
                }
                if (unset && matches!(self.k(end), Rp | Comma))
                    || write(self.k(end))
                    || start > 0 && matches!(self.k(start - 1), Inc | Dec)
                {
                    return self.fatal(i, "Cannot use temporary expression in write context");
                }
            }
        }
        if k == NullsafeMember {
            let start = (1..i)
                .rev()
                .find(|&a| {
                    self.up[a] == parent
                        && matches!(
                            self.k(a),
                            Semi | Lb | Rb | Comma | Amp | Inc | Dec | Assign | As | Return | Arrow
                        )
                        || self.is(a, "yield")
                        || a == parent
                })
                .unwrap_or(0);
            let end = (i + 1..self.t.len()).find(|&a| {
                self.up[a] == parent
                    && (write(self.k(a))
                        || matches!(
                            self.k(a),
                            Semi | Comma | Rp | Rs | Coalesce | Question | Add | Sub | Dot
                        ))
            })?;
            if write(self.k(end)) || unset || matches!(self.k(start), Inc | Dec | As) {
                return self.fatal(i, "Can't use nullsafe operator in write context");
            }
            let h = self.header(self.enclosing(i, |x| self.k(x) == Function));
            if self.k(start) == Amp
                && start > 0
                && matches!(self.k(start - 1), Assign | Ls | Comma | As)
                || (self.k(start) == Return || self.is(start, "yield"))
                    && h != 0
                    && self.k(h + 1) == Amp
                || self.k(start) == Assign
                    && start > 0
                    && self.k(start - 1) == Rs
                    && (self.pair[start - 1]..start).any(|a| self.k(a) == Amp)
            {
                return self.fatal(i, "Cannot take reference of a nullsafe chain");
            }
        }
        if k == Rp {
            let open = self.pair[i];
            let callee = open - 1;
            if !matches!(self.k(callee), Name(_) | Var(_) | Class) {
                return None;
            }
            let before = self.k(callee.saturating_sub(1));
            if before == New {
                if n == Assign {
                    return self.parse(i + 1, "syntax error, unexpected token \"=\"");
                }
                if self.up[open] > 0 && self.k(self.up[open] - 1) == Unset && n == Rp {
                    return self.parse(i+1,"syntax error, unexpected token \")\", expecting \"->\" or \"?->\" or \"[\"");
                }
                return None;
            }
            let mut start = callee;
            while start >= 3 && matches!(self.k(start - 1), Scope | Member | NullsafeMember) {
                start -= 2
            }
            let prefix = self.k(start - 1);
            let direct_unset =
                self.up[open] > 0 && self.k(self.up[open] - 1) == Unset && matches!(n, Rp | Comma);
            let update = write(n) || matches!(prefix, Inc | Dec) || direct_unset;
            if self.is(callee, "strlen")
                && (update
                    || n == Ls && write(self.k(self.pair[i + 1] + 1))
                    || prefix == Amp && start >= 2 && self.k(start - 2) == Assign)
            {
                return self.fatal(
                    callee,
                    "Cannot use result of built-in function in write context",
                );
            }
            if update && !matches!(n, Ls | Member | NullsafeMember) {
                return self.fatal(
                    callee,
                    if matches!(before, Scope | Member | NullsafeMember) {
                        "Can't use method return value in write context"
                    } else {
                        "Can't use function return value in write context"
                    },
                );
            }
        }
        None
    }
}

impl Tree<'_> {
    fn namespace_body(&self, b: usize) -> bool {
        b != 0 && (self.begin(b)..b).any(|x| self.k(x) == Namespace)
    }
    fn names(&self, i: usize) -> Diagnostic {
        let scope = self.up[i];
        let first = (scope + 1..i)
            .rev()
            .find(|&a| self.up[a] == scope && self.k(a) == Namespace)
            .unwrap_or(scope)
            + 1;
        let mut seen = Vec::new();
        for a in first..=i {
            if self.up[a] != scope {
                continue;
            }
            if self.k(a) != Use || self.k(a + 1) == Lp {
                continue;
            }
            let kind = match self.k(a + 1) {
                Function => "function ",
                ConstKeyword => "const ",
                _ => "",
            };
            let mut start = a + 1 + usize::from(!kind.is_empty());
            for end in start..self.t.len() {
                if matches!(self.k(end), Lb | Rb) {
                    break;
                }
                if !matches!(self.k(end), Comma | Semi) {
                    continue;
                }
                if start >= end {
                    return None;
                }
                let alias = self.name(end - 1);
                let split = (start..end).find(|&b| self.k(b) == As).unwrap_or(end);
                let path = std::str::from_utf8(&self.s[self.pos(start)..self.pos(split)])
                    .ok()?
                    .trim()
                    .trim_start_matches('\\');
                let same = |x: &str| {
                    if kind == "const " {
                        x == alias
                    } else {
                        x.eq_ignore_ascii_case(alias)
                    }
                };
                if a == i
                    && (seen.iter().any(|&(k, n)| k == kind && same(n))
                        || (first..a).any(|x| {
                            self.up[x] == scope
                                && self.k(x - 1) != Use
                                && same(self.name(x + 1))
                                && match kind {
                                    "function " => self.k(x) == Function,
                                    "const " => self.k(x) == ConstKeyword,
                                    _ => self.class(x),
                                }
                        }))
                {
                    return self.fatal(
                        a,
                        &format!(
                            "Cannot use {kind}{path} as {alias} because the name is already in use"
                        ),
                    );
                }
                seen.try_reserve(1).ok()?;
                seen.push((kind, alias));
                if self.k(end) == Semi {
                    break;
                }
                start = end + 1;
            }
        }
        None
    }
    fn trait_methods(&self, i: usize, b: usize) -> Diagnostic {
        let end = self.pair[b];
        let mut methods: Vec<(usize, usize)> = Vec::new();
        let mut traits = Vec::new();
        let mut precedence=false;
        for j in b + 1..end {
            if self.up[j] != b || self.k(j) != Use {
                continue;
            }
            for a in j + 1..end {
                match self.k(a) {
                    Semi => break,
                    Lb => {
                        if (a + 1..self.pair[a]).any(|r| self.is(r, "insteadof")) {
                            precedence=true;
                        }
                        break;
                    }
                    Name(_) => {
                        traits.try_reserve(1).ok()?;
                        traits.push(a)
                    }
                    Comma => {}
                    _ => return None,
                }
            }
        }
        if let Some(d)=self.composition(i,b,&traits){return Some(d)}
        if precedence{return None}
        if self.k(i) == Interface && !traits.is_empty() {
            return self.fatal(
                traits[0] - 1,
                &format!(
                    "Cannot use traits inside of interfaces. {} is used in {}",
                    self.name(traits[0]),
                    self.name(i + 1)
                ),
            );
        }
        for a in b + 1..end {
            if self.k(a) != As
                || self.k(a - 2) == Scope
                || self.up[self.up[a]] != b
                || self.k(self.up[a]) != Lb
            {
                continue;
            }
            let method = self.name(a - 1);
            let mut owner = None;
            for &t in &traits {
                let x = self.definition(t)?;
                if self.k(x + 2) != Lb
                    || !(x + 3..self.pair[x + 2]).any(|j| {
                        self.up[j] == x + 2 && self.k(j) == Function && self.is(j + 1, method)
                    })
                {
                    continue;
                }
                if let Some(previous) = owner {
                    let left = self.name(previous);
                    let right = self.name(t);
                    return self.fatal(i,&format!("An alias was defined for method {method}(), which exists in both {left} and {right}. Use {left}::{method} or {right}::{method} to resolve the ambiguity"));
                }
                owner = Some(t)
            }
        }
        for a in traits {
            let def = self.definition(a)?;
            if !self.is(def, "trait") || self.k(def + 2) != Lb {
                return None;
            }
            for f in def + 3..self.pair[def + 2] {
                if self.up[f] != def + 2 {
                    continue;
                }
                if self.is(i, "enum") && matches!(self.k(f), Var(_)) {
                    return self.fatal(
                        i,
                        &format!("Enum {} cannot include properties", self.name(i + 1)),
                    );
                }
                if self.k(f) != Function || self.has_mod(f, Abstract) {
                    continue;
                }
                let m = f + 1;
                if self.is(i, "enum") && self.is(m, "__construct") {
                    return self.fatal(
                        i,
                        &format!(
                            "Enum {} cannot include magic method __construct",
                            self.name(i + 1)
                        ),
                    );
                }
                if (b + 1..end).any(|x| {
                    self.up[x] == b && self.k(x) == Function && self.is(x + 1, self.name(m))
                }) {
                    continue;
                }
                if let Some(&(old, method)) = methods
                    .iter()
                    .find(|&&(u, v)| !self.is(u, self.name(a)) && self.is(v, self.name(m)))
                {
                    return self.fatal(i,&format!("Trait method {}::{} has not been applied as {}::{}, because of collision with {}::{}",self.name(a),self.name(m),self.name(i+1),self.name(m),self.name(old),self.name(method)));
                }
                if methods.len() >= 1024 {
                    return None;
                }
                methods.try_reserve(1).ok()?;
                methods.push((a, m))
            }
        }
        None
    }
    fn return_union(&self, start: usize, end: usize) -> Diagnostic {
        if end <= start || end - start > 64 {
            return None;
        }
        if end == start + 3 {
            if self.k(start + 1) == BitOr
                && (self.k(start) == Static && self.is(start + 2, "object")
                    || self.is(start, "object") && self.k(start + 2) == Static)
            {
                return self.fatal(
                    start,
                    "Type static|object contains both object and a class type, which is redundant",
                );
            }
            if self.k(start + 1) == Amp && (self.k(start) == Static || self.k(start + 2) == Static)
            {
                return self.fatal(start, "Type static cannot be part of an intersection type");
            }
        }
        let mut terms = Vec::new();
        let mut first = start;
        for a in start..=end {
            if a != end && self.k(a) != BitOr {
                continue;
            }
            let mut names = Vec::new();
            for x in first..a {
                match self.k(x) {
                    Name(_) => names.push(self.name(x)),
                    Amp | Lp | Rp => {}
                    _ => return None,
                }
            }
            if names.is_empty() {
                return None;
            }
            terms.push(names);
            first = a + 1;
        }
        for big in &terms {
            for small in &terms {
                if big.len() > small.len()
                    && small
                        .iter()
                        .all(|s| big.iter().any(|b| s.eq_ignore_ascii_case(b)))
                {
                    return self.fatal(
                        start,
                        &format!(
                            "Type {} is redundant as it is more restrictive than type {}",
                            big.join("&"),
                            small.join("&")
                        ),
                    );
                }
            }
        }
        None
    }
}
