//! Early property declaration checks. Valid hooks and readonly storage still
//! require their own lowering and cannot bypass the executable parser.
use super::super::{parameters, DeclarationDiagnostic};
use super::{plan_error, CompileError, Modifiers, Token, Visibility, K};

fn kind<'a>(ts: &[Token<'a>], i: usize) -> K<'a> {
    ts.get(i).map_or(K::Eof, |t| t.k)
}

pub(in crate::compiler) const SETTER_WIDTH: usize = 4;

pub(in crate::compiler) fn setter_at(ts: &[Token<'_>], i: usize) -> Option<Visibility> {
    let visibility = match kind(ts, i) {
        K::Public => Visibility::Public,
        K::Private => Visibility::Private,
        K::Protected => Visibility::Protected,
        _ => return None,
    };
    if kind(ts, i + 1) == K::Lp
        && matches!(kind(ts, i + 2), K::Name(name) if name.eq_ignore_ascii_case(b"set"))
        && kind(ts, i + 3) == K::Rp
    {
        Some(visibility)
    } else {
        None
    }
}

impl Modifiers {
    pub(in crate::compiler) fn setter(
        &mut self,
        ts: &[Token<'_>],
        i: usize,
    ) -> Result<bool, CompileError> {
        let Some(vis) = setter_at(ts, i) else { return Ok(false) };
        if self.setter.replace(vis).is_some() {
            return Err(super::err(ts[i].pos, "duplicate visibility modifier"));
        }
        Ok(true)
    }
}

struct Property<'a> {
    class: &'a [u8],
    name: &'a [u8],
    mods: Modifiers,
    interface: bool,
}
type Diagnostic = Option<DeclarationDiagnostic>;

pub(super) fn check(
    ts: &[Token<'_>],
    start: usize,
    class: &[u8],
    interface: bool,
    readonly_class: bool,
    promotion: Option<usize>,
    diag: &mut Diagnostic,
) -> Result<(), CompileError> {
    let pos = promotion.unwrap_or(ts[start].pos);
    let mut m = Modifiers::default();
    let mut at = start;
    let mut readonly = false;
    loop {
        if kind(ts, at) == K::Readonly {
            if readonly {
                return Err(plan_error(
                    ts[at].pos,
                    true,
                    diag,
                    &[b"Multiple readonly modifiers are not allowed"],
                ));
            }
            readonly = true;
            at += 1;
            continue;
        }
        if m.setter(ts, at)
            .map_err(|e| super::modifier_error(e, true, diag))?
        {
            at += SETTER_WIDTH;
            continue;
        }
        let Some(t) = ts.get(at) else { return Ok(()) };
        match m.add(t.k, t.pos) {
            Ok(true) => at += 1,
            _ => break,
        }
    }
    if at == start {
        return Ok(());
    }
    if readonly {
        match kind(ts, at) {
            K::Function => {
                return Err(plan_error(
                    pos,
                    true,
                    diag,
                    &[b"Cannot use the readonly modifier on a method"],
                ))
            }
            K::ConstKeyword => {
                return Err(plan_error(
                    pos,
                    true,
                    diag,
                    &[b"Cannot use the readonly modifier on a class constant"],
                ))
            }
            _ => {}
        }
    }
    let end = parameters::scan_prefix(ts, at).unwrap_or(at);
    let K::Var(name) = kind(ts, end) else {
        return Ok(());
    };
    let typed = end != at;
    let access = m.visibility.unwrap_or(Visibility::Public);
    let hooks = kind(ts, end + 1) == K::Lb;
    let mut fail = |parts: &[&[u8]]| Err(plan_error(pos, true, diag, parts));
    if interface {
        if m.is_abstract {
            return fail(&[b"Property in interface cannot be explicitly abstract. All interface members are implicitly abstract"]);
        }
        if m.is_final {
            return fail(&[b"Property in interface cannot be final"]);
        }
        if access != Visibility::Public {
            return fail(&[b"Property in interface cannot be protected or private"]);
        }
    }
    if m.is_abstract && m.is_final {
        return fail(&[b"Cannot use the final modifier on an abstract property"]);
    }
    if m.is_final && access == Visibility::Private {
        return fail(&[b"Property cannot be both final and private"]);
    }
    if m.is_abstract && !hooks {
        return fail(&[b"Only hooked properties may be declared abstract"]);
    }
    if let Some(set) = m.setter {
        if m.is_static {
            return fail(&[b"Static property may not have asymmetric visibility"]);
        }
        if !typed {
            return fail(&[
                b"Property with asymmetric visibility ",
                class,
                b"::$",
                name,
                b" must have type",
            ]);
        }
        if set.rank() > access.rank() {
            return fail(&[
                b"Visibility of property ",
                class,
                b"::$",
                name,
                b" must not be weaker than set visibility",
            ]);
        }
    }
    if readonly || readonly_class {
        if hooks {
            return fail(&[b"Hooked properties cannot be readonly"]);
        }
        if !typed {
            return fail(&[
                b"Readonly property ",
                class,
                b"::$",
                name,
                b" must have type",
            ]);
        }
        if m.is_static {
            return fail(&[
                b"Static property ",
                class,
                b"::$",
                name,
                b" cannot be readonly",
            ]);
        }
        if promotion.is_none() && kind(ts, end + 1) == K::Assign {
            return fail(&[
                b"Readonly property ",
                class,
                b"::$",
                name,
                b" cannot have default value",
            ]);
        }
    }
    if !hooks {
        return Ok(());
    }
    if m.is_static {
        return fail(&[b"Cannot declare hooks for static property"]);
    }
    if kind(ts, end + 2) == K::Rb {
        return fail(&[b"Property hook list must not be empty"]);
    }
    Property {
        class,
        name,
        mods: m,
        interface,
    }
    .hooks(ts, end + 2, diag)
}

impl Property<'_> {
    fn hooks(
        &self,
        ts: &[Token<'_>],
        mut at: usize,
        diag: &mut Diagnostic,
    ) -> Result<(), CompileError> {
        let (class, name) = (self.class, self.name);
        let mut seen = 0;
        let mut abstract_hook = false;
        let mut backed = false;
        let private = self.mods.visibility == Some(Visibility::Private);
        let Some(first) = ts.get(at).map(|t| t.pos) else {
            return Ok(());
        };
        while let Some(t) = ts.get(at) {
            if t.k == K::Rb {
                break;
            }
            let mut fail = |parts: &[&[u8]]| Err(plan_error(t.pos, true, diag, parts));
            let final_hook = t.k == K::Final;
            at += usize::from(final_hook);
            let forbidden: &[u8] = match kind(ts, at) {
                K::Public => b"public",
                K::Protected => b"protected",
                K::Private => b"private",
                K::Static => b"static",
                _ => b"",
            };
            if !forbidden.is_empty() {
                return fail(&[
                    b"Cannot use the ",
                    forbidden,
                    b" modifier on a property hook",
                ]);
            }
            if kind(ts, at) == K::Amp {
                at += 1
            }
            let K::Name(hook) = kind(ts, at) else {
                return Ok(());
            };
            let bit = if hook.eq_ignore_ascii_case(b"get") {
                1
            } else if hook.eq_ignore_ascii_case(b"set") {
                2
            } else {
                return fail(&[
                    b"Unknown hook \"",
                    hook,
                    b"\" for property ",
                    class,
                    b"::$",
                    name,
                    b", expected \"get\" or \"set\"",
                ]);
            };
            if seen & bit != 0 {
                return fail(&[b"Cannot redeclare property hook \"", hook, b"\""]);
            }
            seen |= bit;
            at += 1;
            if kind(ts, at) == K::Lp {
                if bit == 1 {
                    return fail(&[
                        b"get hook of property ",
                        class,
                        b"::$",
                        name,
                        b" must not have a parameter list",
                    ]);
                }
                at += 1;
                at = parameters::scan_prefix(ts, at).unwrap_or(at);
                let byref = kind(ts, at) == K::Amp;
                at += usize::from(byref);
                let rest = kind(ts, at) == K::Ellipsis;
                at += usize::from(rest);
                let K::Var(arg) = kind(ts, at) else {
                    return Ok(());
                };
                at += 1;
                let reason: &[u8] = if byref {
                    b"be pass-by-reference"
                } else if rest {
                    b"be variadic"
                } else if kind(ts, at) == K::Assign {
                    b"have a default value"
                } else {
                    b""
                };
                if !reason.is_empty() {
                    return fail(&[
                        b"Parameter $",
                        arg,
                        b" of set hook ",
                        class,
                        b"::$",
                        name,
                        b" must not ",
                        reason,
                    ]);
                }
                if kind(ts, at) != K::Rp {
                    return Ok(());
                }
                at += 1;
            }
            let abstract_here =
                kind(ts, at) == K::Semi && (self.interface || self.mods.is_abstract);
            if final_hook && abstract_here {
                return fail(&[b"Property hook cannot be both abstract and final"]);
            }
            if final_hook && private {
                return fail(&[b"Property hook cannot be both final and private"]);
            }
            if abstract_here && private {
                return fail(&[b"Property hook cannot be both abstract and private"]);
            }
            abstract_hook |= abstract_here;
            match kind(ts, at) {
                K::Semi => {
                    at += 1;
                    continue;
                }
                K::Arrow => {
                    backed |= bit == 2;
                }
                K::Lb => {}
                _ => return Ok(()),
            }
            let mut depth = 0usize;
            let expression = kind(ts, at) == K::Arrow;
            loop {
                let k = kind(ts, at);
                at += 1;
                match k {
                    K::Eof => return Ok(()),
                    K::Lb => depth += 1,
                    K::Rb if depth == 0 => return Ok(()),
                    K::Rb => {
                        depth -= 1;
                        if !expression && depth == 0 {
                            break;
                        }
                    }
                    K::Semi if expression && depth == 0 => break,
                    K::Var(b"this")
                        if kind(ts, at) == K::Member && kind(ts, at + 1) == K::Name(name) =>
                    {
                        backed = true
                    }
                    _ => {}
                }
            }
        }
        if kind(ts, at) != K::Rb {
            return Ok(());
        }
        if self.mods.is_abstract && !abstract_hook {
            return Err(plan_error(
                first,
                true,
                diag,
                &[
                    b"Abstract property ",
                    class,
                    b"::$",
                    name,
                    b" must specify at least one abstract hook",
                ],
            ));
        }
        if !backed && self.mods.setter.is_some() && matches!(seen, 1 | 2) {
            return Err(plan_error(
                first,
                true,
                diag,
                &[
                    if seen == 1 {
                        b"Read-only"
                    } else {
                        b"Write-only"
                    },
                    b" virtual property ",
                    class,
                    b"::$",
                    name,
                    b" must not specify asymmetric visibility",
                ],
            ));
        }
        Ok(())
    }
}
