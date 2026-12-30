//! Recovery for closed, directly inherited properties and literal constants.
//! Only declarations in the bounded token tree participate in this pass.
use super::*;
struct Field<'a> {
    name: &'a str,
    ty: String,
    constant: bool,
    readonly: bool,
    final_: bool,
    private: bool,
    at: usize,
    type_start: usize,
    type_end: usize,
    hook: Option<usize>,
}
impl Tree<'_> {
    fn field_type(&self, start: usize, end: usize) -> Option<String> {
        if start > end || end - start > 48 {
            return None;
        }
        let mut s = String::new();
        for i in start..end {
            match self.k(i) {
                Name(_) | Array | True | False | Null | Static => s.push_str(self.name(i)),
                BitOr => s.push('|'),
                Amp => s.push('&'),
                Question => s.push('?'),
                Lp => s.push('('),
                Rp => s.push(')'),
                _ => return None,
            }
        }
        if s.contains('|') {
            let mut types = s.split('|').collect::<Vec<_>>();
            let order = [
                "static", "object", "array", "string", "int", "float", "bool", "false", "true",
                "null",
            ];
            types.sort_by_key(|v| {
                order
                    .iter()
                    .position(|x| v.eq_ignore_ascii_case(x))
                    .map_or(0, |n| n + 1)
            });
            s = types.join("|")
        }
        Some(s)
    }
    fn fields(&self, b: usize) -> Option<Vec<Field<'_>>> {
        let mut list = Vec::new();
        let mut j = b + 1;
        while j < self.pair[b] {
            let start = j;
            while matches!(
                self.k(j),
                Public | Private | Protected | Final | Readonly | Static | Abstract
            ) {
                j += 1
            }
            let constant = self.k(j) == ConstKeyword;
            j += usize::from(constant);
            let stop =
                (j..self.pair[b]).find(|&p| self.up[p] == b && matches!(self.k(p), Semi | Lb))?;
            let next = if self.k(stop) == Lb {
                self.pair[stop] + 1
            } else {
                stop + 1
            };
            if self.k(j) != Function && (j > start || constant) {
                let key = (j..stop).find(|&p| {
                    self.up[p] == b
                        && if constant {
                            self.k(p + 1) == Assign
                        } else {
                            matches!(self.k(p), Var(_))
                        }
                })?;
                let ty = self.field_type(j, key)?;
                let mut at = key;
                loop {
                    if list.len() >= 64 {
                        return None;
                    }
                    list.push(Field {
                        name: self.name(at),
                        ty: ty.clone(),
                        constant,
                        readonly: (start..j).any(|p| self.k(p) == Readonly),
                        final_: (start..j).any(|p| self.k(p) == Final),
                        private: (start..j).any(|p| self.k(p) == Private),
                        at,
                        type_start: j,
                        type_end: key,
                        hook: (self.k(stop) == Lb).then_some(stop),
                    });
                    let Some(comma) =
                        (at + 1..stop).find(|&p| self.up[p] == b && self.k(p) == Comma)
                    else {
                        break;
                    };
                    at = comma + 1;
                    if at >= stop {
                        return None;
                    }
                }
            }
            j = next;
        }
        Some(list)
    }
    pub(super) fn field_errors(&self, i: usize, b: usize) -> Diagnostic {
        if self.up[i] != 0
            || !matches!(self.k(i), Class | Interface)
            || !matches!(self.k(i + 1), Name(_))
        {
            return None;
        }
        let owner = self.name(i + 1);
        let fields = self.fields(b)?;
        for f in &fields {
            let n = f.name;
            let ty = f.ty.as_str();
            if !f.constant {
                if let Some(position) = (f.type_start..f.type_end).find(|&position| self.k(position) == Static) {
                    return self.parse(position, r#"syntax error, unexpected token "static""#);
                }
            }
            if f.constant && matches!(ty, "void" | "never" | "callable") {
                return self.fatal(
                    f.at,
                    &format!("Class constant {owner}::{n} cannot have type {ty}"),
                );
            }
            if !ty.is_empty()
                && self.k(f.at + 1) == Assign
                && matches!(self.k(f.at + 3), Semi | Comma | Lb)
            {
                let actual = match self.k(f.at + 2) {
                    Num(raw) if raw.iter().all(u8::is_ascii_digit) => "int",
                    Str(..) => "string",
                    Null => "null",
                    True | False => "bool",
                    _ => "",
                };
                let simple = ty
                    .split('|')
                    .all(|t| matches!(t, "int" | "float" | "string" | "array" | "bool" | "null"));
                let mismatch = simple
                    && !matches!(actual, "" | "null")
                    && !ty
                        .split('|')
                        .any(|t| t == actual || t == "float" && actual == "int")
                    || actual == "null" && ty.contains('&') && !ty.contains("null");
                if mismatch {
                    let kind = if f.constant {
                        "value for class constant"
                    } else {
                        "default value for property"
                    };
                    return self.fatal(
                        f.at,
                        &format!("Cannot use {actual} as {kind} {owner}::{n} of type {ty}"),
                    );
                }
            }
            if let Some(h) = f.hook {
                for k in h + 1..self.pair[h] {
                    if self.up[k] != h || !self.is(k, "set") || self.k(k + 1) != Lp {
                        continue;
                    }
                    let v = self.pair[k + 1].checked_sub(1)?;
                    if !matches!(self.k(v), Var(_)) {
                        continue;
                    }
                    let param = self.field_type(k + 2, v)?;
                    let subtype = |t: &str| {
                        self.t.iter().enumerate().any(|(x, _)| {
                            self.class(x)
                                && self.is(x + 1, t)
                                && matches!(self.k(x + 2), Extends | Implements)
                                && self.is(x + 3, &param)
                        })
                    };
                    if param != "mixed"
                        && !ty.split('|').all(|t| {
                            param.split('|').any(|p| p.eq_ignore_ascii_case(t)) || subtype(t)
                        })
                    {
                        // A named type declared later is resolved during class linking.
                        let deferred =
                            self.t
                                .iter()
                                .enumerate()
                                .skip(self.pair[b] + 1)
                                .any(|(x, _)| {
                                    self.class(x) && (self.is(x + 1, &param) || self.is(x + 1, ty))
                                });
                        return self.fatal(if deferred{i}else{k},&format!("Type of parameter {} of hook {owner}::{n}::set must be compatible with property type",self.name(v)));
                    }
                }
            }
        }
        if !matches!(self.k(i + 2), Extends | Implements) {
            return None;
        }
        let parent = self.definition(i + 3)?;
        let base = self.name(parent + 1);
        let open = (parent + 2..i).find(|&p| self.k(p) == Lb)?;
        let inherited = self.fields(open)?;
        for f in &fields {
            let n = f.name;
            let Some(old) = inherited
                .iter()
                .find(|x| x.constant == f.constant && x.name == n && !x.private)
            else {
                continue;
            };
            let ty = &old.ty;
            if f.constant {
                if !ty.is_empty()
                    && ty != "mixed"
                    && !ty.eq_ignore_ascii_case(&f.ty)
                    && (f.ty.is_empty()
                        || matches!(ty.as_str(), "int" | "string" | "bool" | "float")
                        || ty.starts_with('?')
                            && f.ty.starts_with('?')
                            && self.definition(f.at - 1).is_none())
                {
                    return self.fatal(
                        i,
                        &format!(
                            "Type of {owner}::{n} must be compatible with {base}::{n} of type {ty}"
                        ),
                    );
                }
                continue;
            }
            if self.k(i + 2) == Implements {
                continue;
            }
            if old.final_ {
                return self.fatal(i, &format!("Cannot override final property {base}::{n}"));
            }
            if old.readonly != f.readonly {
                let (a, c) = if old.readonly {
                    ("readonly", "non-readonly")
                } else {
                    ("non-readonly", "readonly")
                };
                return self.fatal(
                    i,
                    &format!("Cannot redeclare {a} property {base}::{n} as {c} {owner}::{n}"),
                );
            }
            if old.hook.is_some_and(|h| {
                !(h + 1..self.pair[h]).any(|k| {
                    self.name(k) == "$this"
                        && self.k(k + 1) == Member
                        && Some(self.name(k + 2)) == n.strip_prefix('$')
                })
            }) {
                continue;
            }
            // Alias targets are resolved at runtime. Avoid a premature
            // compile-time mismatch when either type may be an alias.
            if self
                .t
                .iter()
                .enumerate()
                .any(|(x, _)| self.is(x, "class_alias"))
            {
                continue;
            }
            let derives = |child: &str, parent: &str| {
                (1..i).any(|x| {
                    self.class(x)
                        && self.is(x + 1, child)
                        && matches!(self.k(x + 2), Extends | Implements)
                        && self.is(x + 3, parent)
                })
            };
            let canonical = |s: &str| {
                let mut parts = s
                    .trim_start_matches('?')
                    .split('|')
                    .map(|t| {
                        let mut names = t
                            .trim_matches(['(', ')'])
                            .split('&')
                            .map(str::to_ascii_lowercase)
                            .collect::<Vec<_>>();
                        let all = names.clone();
                        names.retain(|base| {
                            !all.iter()
                                .any(|child| child != base && derives(child, base))
                        });
                        names.sort();
                        names.join("&")
                    })
                    .collect::<Vec<_>>();
                if s.starts_with('?') {
                    parts.push("null".into())
                }
                if parts.iter().any(|x| x == "iterable") {
                    parts.retain(|x| x != "iterable");
                    parts.push("array".into());
                    parts.push("traversable".into());
                }
                let all = parts.clone();
                parts.retain(|child| {
                    !all.iter().any(|parent| {
                        child != parent
                            && (derives(child, parent)
                                || child == "traversable" && parent == "object")
                    })
                });
                parts.sort();
                parts.dedup();
                parts
            };
            if canonical(ty) != canonical(&f.ty)
                && ![ty.as_str(), &f.ty]
                    .iter()
                    .any(|t| matches!(*t, "self" | "parent" | "static"))
            {
                let need = if ty.is_empty() {
                    "must not be defined".to_owned()
                } else {
                    format!("must be {ty}")
                };
                return self.fatal(
                    i,
                    &format!("Type of {owner}::{n} {need} (as in class {base})"),
                );
            }
        }
        None
    }
}
