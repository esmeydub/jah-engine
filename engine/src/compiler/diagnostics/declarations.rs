//! Declaration tables and grammar errors for rejected, bounded token trees.
use super::*;
impl Tree<'_> {
    pub(super) fn declarations(
        &self,
        path: Option<&std::path::Path>,
        error: &CompileError,
    ) -> Diagnostic {
        let mut types = Vec::new();
        let mut labels = Vec::new();
        for i in 1..self.t.len() - 1 {
            let k = self.k(i);
            let prev = self.k(i - 1);
            let next = self.k(i + 1);
            let parent = self.up[i];
            if k == ConstKeyword && matches!(next, Null | False | True) && self.k(i + 2) == Assign {
                return self.fatal(
                    i,
                    &format!("Cannot redeclare constant '{}'", self.name(i + 1)),
                );
            }
            if parent == 0
                && matches!(k, Name(_))
                && next == Colon
                && matches!(prev, Semi | Eof | Colon | Rb)
            {
                if labels.contains(&self.name(i)) {
                    return self.fatal(i, &format!("Label '{}' already defined", self.name(i)));
                }
                labels.try_reserve(1).ok()?;
                labels.push(self.name(i));
            }
            if parent == 0
                && (k == Function || self.class(i))
                && !matches!(prev, Use | Scope | New | Member)
            {
                if next == Static {
                    return self.parse(
                        i + 1,
                        r#"syntax error, unexpected token "static", expecting identifier"#,
                    );
                }
                if !matches!(next, Name(_)) {
                    continue;
                }
                let function = k == Function;
                let name = self.name(i + 1);
                if name.is_empty() {
                    continue;
                }
                if !function
                    && name.eq_ignore_ascii_case("stdClass")
                    && !(1..i).any(|j| self.k(j) == Namespace)
                {
                    return self.fatal(i, "Cannot redeclare class stdClass");
                }
                for &(f, old) in &types {
                    if f != function || !self.name(old + 1).eq_ignore_ascii_case(name) {
                        continue;
                    }
                    let line = 1 + self.s[..self.pos(old)]
                        .iter()
                        .filter(|&&b| b == b'\n')
                        .count();
                    let file = path?.to_str()?;
                    let prior = self.name(old).to_ascii_lowercase();
                    let id = if function {
                        format!("{name}()")
                    } else {
                        self.name(old + 1).to_owned()
                    };
                    return self.fatal(
                        i,
                        &format!(
                            "Cannot redeclare {prior} {id} (previously declared in {file}:{line})"
                        ),
                    );
                }
                types.try_reserve(1).ok()?;
                types.push((function, i));
            }
            if k == Use
                && parent != 0
                && self.k(self.begin(parent)) == Class
                && matches!(next, Name(_))
                && self.k(i + 2) == Semi
            {
                let id = self.name(i + 1);
                if !(1..self.t.len()).any(|j| self.is(j,"trait") || self.class(j) && self.is(j + 1, id))
                    && !(1..self.t.len())
                        .any(|j| self.k(j) == Namespace || self.is(j, "spl_autoload_register"))
                {
                    return self.fatal(self.begin(parent), &format!("Trait \"{id}\" not found"));
                }
            }
            if self.is(i, "__halt_compiler") && parent != 0 && !self.namespace_body(parent) {
                return self.fatal(
                    i,
                    "__HALT_COMPILER() can only be used from the outermost scope",
                );
            }
            if k == Question
                && error.message == "chained ternary requires parentheses"
                && self.pos(i) == error.offset
            {
                if let Some(a) = (1..i)
                    .rev()
                    .find(|&a| self.up[a] == parent && self.k(a) == Question)
                {
                    let (expr, left, right) = match (self.k(a + 1) == Colon, next == Colon) {
                        (false, false) => (
                            "a ? b : c ? d : e",
                            "(a ? b : c) ? d : e",
                            "a ? b : (c ? d : e)",
                        ),
                        (true, false) => ("a ?: b ? c : d", "(a ?: b) ? c : d", "a ?: (b ? c : d)"),
                        (false, true) => ("a ? b : c ?: d", "(a ? b : c) ?: d", "a ? b : (c ?: d)"),
                        _ => continue,
                    };
                    return self.fatal(a,&format!("Unparenthesized `{expr}` is not supported. Use either `{left}` or `{right}`"));
                }
            }
            if k == Scope && matches!(prev, Rp | Rs) {
                let open = self.pair[i - 1];
                let before = self.k(open.saturating_sub(1));
                if !matches!(
                    before,
                    Assign | Eof | Semi | Echo | Lb | Comma | Lp | Return
                ) {
                    continue;
                }
                if next == Class && (self.begin(i)..open).any(|j| self.k(j) == ConstKeyword) {
                    return self.fatal(
                        i,
                        "(expression)::class cannot be used in constant expressions",
                    );
                }
                let body = &self.t[open + 1..i - 1];
                if prev == Rs && body.is_empty()
                    || prev == Rp
                        && matches!(
                            body,
                            [Token { k: Num(_), .. }]
                                | [Token { k: Sub | Add, .. }, Token { k: Num(_), .. }]
                        )
                {
                    return self.fatal(open, "Illegal class name");
                }
                if next == Class
                    && matches!(
                        body,
                        [
                            Token { k: Num(_), .. },
                            Token {
                                k: Add | Sub | Mul,
                                ..
                            },
                            Token { k: Num(_), .. }
                        ]
                    )
                    && body.iter().all(
                        |t| !matches!(t.k,Num(v) if v.len()>8 || !v.iter().all(u8::is_ascii_digit)),
                    )
                {
                    return self.fatal(open, "Cannot use \"::class\" on int");
                }
            }
            if k == NamespaceSeparator
                && prev == Lb
                && (self.begin(parent)..parent).any(|a| self.k(a) == Use)
            {
                return self.parse(i,&format!(r#"syntax error, unexpected fully qualified name "\{}", expecting identifier or namespaced name or "function" or "const""#,self.name(i+1)));
            }
            if k == NamespaceSeparator
                && matches!(prev, Name(_))
                && self.pos(i) > self.pos(i - 1) + self.name(i - 1).len()
                && !self.is(i - 1, "as")
            {
                return self.parse(i, r#"syntax error, unexpected token "\""#);
            }
            if k == Namespace && next == Namespace && self.k(i + 2) == NamespaceSeparator {
                return self.parse(i+1,&format!(r#"syntax error, unexpected namespace-relative name "{}\{}", expecting "{{""#,self.name(i+1),self.name(i+3)));
            }
            if k == Amp && matches!(prev, Add | Sub) && !matches!(next, Var(_)) {
                return self.parse(i, r#"syntax error, unexpected token "&""#);
            }
            if self.attribute(i) && prev == Amp {
                return self.parse(i, "syntax error, unexpected token \"#[\"");
            }
            if k == Foreach && self.k(parent) == Ls && prev == Comma {
                return self.parse(
                    i,
                    r#"syntax error, unexpected token "foreach", expecting "]""#,
                );
            }
            if matches!(k, Name(_))
                && matches!(next, Var(_))
                && prev == Comma
                && self.k(parent) == Lb
                && self.k(self.begin(parent)) == Class
            {
                return self.parse(
                    i,
                    &format!(
                        r#"syntax error, unexpected identifier "{}", expecting variable"#,
                        self.name(i)
                    ),
                );
            }
            if k == Div
                && matches!(prev, Var(_))
                && self.k(parent) == Lp
                && parent >= 3
                && self.k(parent - 2) == Function
            {
                return self.parse(i, r#"syntax error, unexpected token "/", expecting ")""#);
            }
            if k == Lb
                && matches!(prev, Var(_))
                && self.k(parent) == Lp
                && self.k(parent - 1) != Member
                && !(parent >= 2 && self.is(parent - 1, "__construct")
                    && self.k(parent - 2) == Function
                    && self.class(self.header(self.up[parent])))
                && self.pair[i] + 1 == self.pair[parent]
            {
                return self.parse(i, r#"syntax error, unexpected token "{", expecting ")""#);
            }
            if matches!(k, Num(_))
                && (matches!(prev, Num(_))
                    || prev == Rp && self.pair[i - 1] + 2 == i - 1 && self.is(i - 2, "mixed"))
            {
                let suffix = if self.k(parent) == Lp {
                    ", expecting \")\""
                } else {
                    ""
                };
                return self.parse(
                    i,
                    &format!(
                        "syntax error, unexpected integer \"{}\"{suffix}",
                        self.name(i)
                    ),
                );
            }
        }
        None
    }
}
