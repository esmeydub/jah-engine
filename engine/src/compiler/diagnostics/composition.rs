//! Validate closed trait imports before constructing a class table. Decline
//! unknown expressions and inherited members rather than guessing their value.
use super::*;
impl Tree<'_> {
    pub(super) fn composition(&self, i: usize, b: usize, traits: &[usize]) -> Diagnostic {
        if self.up[i] != 0 || traits.is_empty() || traits.len() > 64 {
            return None;
        }
        let dest = self.name(i + 1);
        let end = self.pair[b];
        let mut excluded: Vec<(usize, usize)> = Vec::new();
        let has = |def: usize, m: usize| {
            (def + 3..self.pair[def + 2]).any(|j| {
                self.up[j] == def + 2 && self.k(j) == Function && self.is(j + 1, self.name(m))
            })
        };
        let owner = |t: usize| -> Diagnostic {
            let n = self.name(t);
            if reserved(n) {
                let statement = (b + 1..self.up[t])
                    .rev()
                    .find(|&j| self.up[j] == b && self.k(j) == Use)?;
                return self.fatal(
                    statement,
                    &format!("Cannot use \"{n}\" as trait name, as it is reserved"),
                );
            }
            let Some(def) = self.definition(t) else {
                if (i + 1..self.t.len()).any(|j| self.is(j, "trait") && self.is(j + 1, n)) {
                    return None;
                }
                return self.fatal(i, &format!("Could not find trait {n}"));
            };
            if self.k(def) == Class {
                return self.fatal(i,&format!("Class {n} is not a trait, Only traits may be used in 'as' and 'insteadof' statements"));
            }
            if !traits.iter().any(|&v| self.is(v, n)) {
                return self.fatal(i, &format!("Required Trait {n} wasn't added to {dest}"));
            }
            None
        };
        for a in b + 1..end {
            if self.k(a) != As && !self.is(a, "insteadof") {
                continue;
            }
            let block = self.up[a];
            if self.k(block) != Lb
                || self.up[block] != b
                || !(b + 1..block)
                    .rev()
                    .take_while(|&j| !matches!(self.k(j), Semi | Rb))
                    .any(|j| self.k(j) == Use)
            {
                continue;
            }
            let m = a - 1;
            if self.k(m) == Echo && self.s[self.pos(m)..].starts_with(b"<?=") {
                return self.parse(m, "Cannot use \"<?=\" as an identifier");
            }
            if self.name(m).is_empty()
                || matches!(self.k(m), Namespace | NamespaceSeparator)
                || self.k(m - 1) == NamespaceSeparator
            {
                continue;
            }
            let method = self.name(m);
            let alias = self.k(a) == As;
            if self.k(m - 1) == Scope {
                let t = m - 2;
                let n = self.name(t);
                if let Some(d) = owner(t) {
                    return Some(d);
                }
                let def = self.definition(t)?;
                if !self.is(def, "trait")
                    || self.k(def + 2) != Lb
                    || (def + 3..self.pair[def + 2]).any(|j| self.k(j) == Use)
                {
                    return None;
                }
                if !has(def, m) {
                    let what = if alias {
                        "An alias"
                    } else {
                        "A precedence rule"
                    };
                    return self.fatal(
                        i,
                        &format!(
                            "{what} was defined for {n}::{method} but this method does not exist"
                        ),
                    );
                }
                if !alias {
                    for u in a + 1..self.pair[block] {
                        if self.k(u) == Semi {
                            break;
                        }
                        if self.k(u) == Comma {
                            continue;
                        }
                        if matches!(self.k(u), Namespace | NamespaceSeparator)
                            || self.k(u + 1) == NamespaceSeparator
                        {
                            return None;
                        }
                        if let Some(d) = owner(u) {
                            return Some(d);
                        }
                        if self.is(u, n) {
                            return self.fatal(i,&format!("Inconsistent insteadof definition. The method {method} is to be used from {n}, but {n} is also on the exclude list"));
                        }
                        if excluded
                            .iter()
                            .any(|&(x, y)| self.is(x, self.name(u)) && self.is(y, method))
                        {
                            return self.fatal(i,&format!("Failed to evaluate a trait precedence ({method}). Method of trait {} was defined to be excluded multiple times",self.name(u)));
                        }
                        excluded.try_reserve(1).ok()?;
                        excluded.push((u, m));
                    }
                }
            } else if alias {
                let mut found = false;
                for &t in traits {
                    let def = self.definition(t)?;
                    if self.k(def + 2) != Lb
                        || (def + 3..self.pair[def + 2]).any(|j| self.k(j) == Use)
                    {
                        return None;
                    }
                    found |= has(def, m);
                }
                if !found {
                    let mut j = a + 1;
                    while modifier(self.k(j)) {
                        j += 1;
                    }
                    if self.k(j) == Semi {
                        return self.fatal(i,&format!("The modifiers of the trait method {method}() are changed, but this method does not exist. Error"));
                    }
                    return self.fatal(i,&format!("An alias ({}) was defined for method {method}(), but this method does not exist",self.name(j)));
                }
            }
        }
        // A declaration diagnostic cannot replay earlier output.
        if (1..i).any(|j| self.up[j] == 0 && matches!(self.k(j), Echo | Print | InlineText(_))) {
            return None;
        }
        let mut seen: Vec<(usize, usize, usize, usize)> = Vec::new();
        for &t in std::iter::once(&(i + 1)).chain(traits.iter()) {
            let open = if t == i + 1 {
                b
            } else {
                let def = self.definition(t)?;
                if !self.is(def, "trait") || self.k(def + 2) != Lb {
                    return None;
                }
                def + 2
            };
            let mut start = open + 1;
            for j in open + 1..self.pair[open] {
                if self.up[j] != open {
                    continue;
                }
                if self.k(j) == Lb {
                    start = self.pair[j] + 1;
                    continue;
                }
                if self.k(j) != Semi || j < start {
                    continue;
                }
                let from = start;
                start = j + 1;
                if (from..j).any(|p| matches!(self.k(p), Function | Use | Comma)) {
                    continue;
                }
                let eq = (from..j).find(|&p| self.k(p) == Assign).unwrap_or(j);
                let Some(key) = eq.checked_sub(1) else {
                    continue;
                };
                let prop = matches!(self.k(key), Var(_));
                if !prop && !(from..key).any(|p| self.k(p) == ConstKeyword) {
                    continue;
                }
                if t != i + 1
                    && prop
                    && self.has_mod(i, Readonly)
                    && !(from..key).any(|p| self.k(p) == Readonly)
                {
                    return self.fatal(i,&format!("Readonly class {dest} cannot use trait with a non-readonly property {}::{}",self.name(t),self.name(key)));
                }
                if let Some(&(prior, x, y, k)) = seen
                    .iter()
                    .find(|&&(_, _, _, k)| self.name(k) == self.name(key))
                {
                    if t == prior {
                        continue;
                    }
                    let mods = |a: usize, z: usize| {
                        [Private, Protected, Static, Readonly, Final]
                            .map(|kind| (a..z).any(|p| self.k(p) == kind))
                    };
                    let types = |a: usize, z: usize| {
                        (a..z)
                            .map(move |p| self.k(p))
                            .filter(|&k| !modifier(k) && k != ConstKeyword)
                    };
                    let literal = |a: usize, z: usize| {
                        matches!(self.k(a), Assign)
                            && a + 2 == z
                            && matches!(self.k(a + 1), Num(_) | Str(..) | True | False | Null)
                    };
                    let values = literal(eq, j)
                        && literal(k + 1, y)
                        && match (self.k(eq + 1), self.k(k + 2)) {
                            (Num(a), Num(b)) => {
                                a != b
                                    && [a, b].iter().all(|n| {
                                        n.len() < 18
                                            && !n.starts_with(b"0")
                                            && n.iter().all(u8::is_ascii_digit)
                                    })
                            }
                            (Str(a, _), Str(b, _)) => {
                                a != b && !a.contains(&92) && !b.contains(&92)
                            }
                            (True, False) | (False, True) => true,
                            _ => false,
                        };
                    let simple = |a, z| {
                        types(a,z).all(|k|matches!(k,Question|Array)||matches!(k,Name(n) if [b"int".as_slice(),b"string",b"bool",b"float"].contains(&n)))
                    };
                    if mods(from, key) != mods(x, k)
                        || values
                        || (simple(from, key) && simple(x, k) && !types(from, key).eq(types(x, k)))
                    {
                        let kind = if prop { "property" } else { "constant" };
                        return self.fatal(i,&format!("{} and {} define the same {kind} ({}) in the composition of {dest}. However, the definition differs and is considered incompatible. Class was composed",self.name(prior),self.name(t),self.name(key)));
                    }
                } else {
                    seen.try_reserve(1).ok()?;
                    seen.push((t, from, j, key));
                }
            }
        }
        None
    }
}
