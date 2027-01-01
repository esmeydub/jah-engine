//! Choose a lowering before execution. Runtime errors never trigger a replay.
pub(super) fn supports(message: &str, token: &[u8], source: &[u8]) -> bool {
    match message {
        "unsupported keyword" => {
            let name = token
                .split(|b| !b.is_ascii_alphanumeric() && *b != b'_')
                .next()
                .unwrap_or_default();
            [
                b"clone".as_slice(),
                b"enum",
                b"global",
                b"yield",
                b"from",
                b"trait",
                b"declare",
                b"exit",
                b"die",
                b"goto",
                b"eval",
                b"__halt_compiler",
            ]
            .iter()
            .any(|m| name.eq_ignore_ascii_case(m))
        }
        "unsupported token" => token.starts_with(b"#[") || token.starts_with(b"@"),
        "unsupported variable name" => token.starts_with(b"$$") || token.starts_with(b"${"),
        "invalid or duplicate class name" => source
            .windows(9)
            .any(|w| w.eq_ignore_ascii_case(b"namespace")),
        "unexpected token"
        | "global noncompound import diagnostic unsupported"
        | "scoped class literal outside class"
        | "static expression not supported"
        | "deprecated global constant requires request diagnostics"
        | "scoped or reserved class literal unsupported"
        | "callback named arguments not yet verified"
        | "general typed reference parameter unsupported"
        | "catch variable outside closed scalar method domain"
        | "unsupported module composition"
        | "expected static property name"
        | "method argument count"
        | "method defaults/references unsupported"
        | "compound scoped return type unsupported"
        | "implicit nullable parameter unsupported"
        | "required parameter after optional unsupported"
        | "unsupported argument count"
        | "unknown named argument"
        | "duplicate argument"
        | "duplicate variadic named argument"
        | "missing argument before a supplied parameter"
        | "invalid property set visibility"
        | "class metadata or method domain invalid"
        | "unknown static instance method"
        | "compound assignment append unsupported"
        | "property update with a diagnostic callback"
        | "late static return type unsupported"
        | "Throwable construction outside closed scalar method domain"
        | "arrow lexical variable not in enclosing scope"
        | "expected supported expression"
        | "expected variable"
        | "special variable unsupported"
        | "magic method unsupported"
        | "interface must be declared before use"
        | "unknown class"
        | "expected static class name"
        | "Closure parameter form not yet supported"
        | "variadic reference unsupported"
        | "default reference parameter unsupported"
        | "default must be a supported scalar constant expression"
        | "unsupported scalar constant expression atom"
        | "unsupported operation in global constant expression"
        | "expected literal array in constant unpack"
        | "reference append unsupported"
        | "foreach reference requires distinct named root and destinations"
        | "classes outside closed element reference domain"
        | "unknown function"
        | "expected method name"
        | "expected function name"
        | "unsupported statement"
        | "string interpolation unsupported"
        | "invalid property declaration modifiers"
        | "expected untyped public property"
        | "expected method parameter"
        | "parent must be a preceding user class"
        | "expected user class name"
        | "scoped dynamic static call unsupported"
        | "static properties unsupported"
        | "class declaration must be top-level"
        | "nested class unsupported"
        | "static or abstract constructor unsupported"
        | "unknown explicit static class" => true,
        msg => msg.starts_with("element reference domain:"),
    }
}
