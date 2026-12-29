//! Pre-link closed declarations. Runtime aliases are limited to unconditional,
//! literal bindings; reject paths where a conditional call could change lookup.
use super::*;
const ANON: [&[u8]; 8] = [
    b"JahAnon0",
    b"JahAnon1",
    b"JahAnon2",
    b"JahAnon3",
    b"JahAnon4",
    b"JahAnon5",
    b"JahAnon6",
    b"JahAnon7",
];
pub(in crate::compiler) fn modules<'a>(
    mut ts: Vec<Token<'a>>,
    generators_out: &mut Vec<(&'a [u8], &'a [u8])>,
    anon: &mut Vec<&'a [u8]>,
) -> Result<Vec<Token<'a>>> {
    if ts.len() > MAX {
        return Err(fail());
    }
    if ts.iter().any(|t| t.k == Var(b"GLOBALS")) {
        // At main scope the CV and the matching global table entry are one location.
        if ts.iter().any(|t| t.k == Fn) {
            return Err(fail());
        }
        let map = pairs(&ts)?;
        let mut scope = None;
        let mut bind_at = None;
        let mut i = 0;
        let mut v = Vec::new();
        while i < ts.len() {
            let mut t = ts[i];
            if t.k == Function {
                if scope.is_some() {
                    return Err(fail());
                }
                let open = (i + 1..ts.len())
                    .find(|&j| matches!(ts[j].k, Lb | Semi))
                    .ok_or_else(fail)?;
                if ts[open].k == Lb {
                    scope = Some((i, map[open]));
                    bind_at = Some(open);
                }
            }
            if bind_at == Some(i) {
                let (begin, end) = scope.ok_or_else(fail)?;
                let mut keys = Vec::new();
                for j in i + 1..end {
                    if ts[j].k != Var(b"GLOBALS") {
                        continue;
                    }
                    let Str(key, _) = token(&ts, j + 2) else {
                        return Err(fail());
                    };
                    if keys.contains(&key) {
                        continue;
                    }
                    if ts[begin..end].iter().any(|t| t.k == Var(key))
                        || ts[i + 1..end].iter().any(|t| t.k == Unset)
                    {
                        return Err(fail());
                    }
                    add(&mut keys, key, 64)?;
                }
                add(&mut v, t, MAX)?;
                for key in keys {
                    for k in [Name(b"global"), Var(key), Semi] {
                        add(&mut v, Token { k, pos: t.pos }, MAX)?
                    }
                }
                i += 1;
                continue;
            }
            if scope.is_some_and(|(_, end)| i == end) {
                scope = None;
                bind_at = None;
            }
            if t.k == Var(b"GLOBALS") {
                let key=match token(&ts,i+2){
                    Str(key,_)=>key,
                    Num(key) if super::super::decimal_variable(key)=>key,
                    _=>return Err(fail())
                };
                if token(&ts, i + 1) != Ls
                    || token(&ts, i + 3) != Rs
                    || !(crate::execution::classes::identifier(key)||super::super::decimal_variable(key))
                    || super::super::special_variable(key)
                    || key == b"this"
                {
                    return Err(fail());
                }
                t.k = Var(key);
                i += 3;
            }
            add(&mut v, t, MAX)?;
            i += 1;
        }
        ts = v;
    }
    if ts.windows(2).any(|p| p[0].k == New && p[1].k == Class) {
        if ts
            .iter()
            .any(|t| t.k == Namespace || ANON.iter().any(|id| word(t.k, id)))
        {
            return Err(fail());
        }
        let map = pairs(&ts)?;
        let mut tail = Vec::new();
        let mut v = Vec::new();
        let mut i = 0;
        while i < ts.len() - 1 {
            let t = ts[i];
            add(&mut v, t, MAX)?;
            i += 1;
            if t.k != New || token(&ts, i) != Class {
                continue;
            }
            let id = *ANON.get(anon.len()).ok_or_else(fail)?;
            add(anon, id, 8)?;
            let n = Token {
                k: Name(id),
                pos: ts[i].pos,
            };
            add(&mut v, n, MAX)?;
            add(&mut tail, ts[i], MAX)?;
            add(&mut tail, n, MAX)?;
            i += 1;
            if token(&ts, i) == Lp {
                extend(&mut v, &ts[i..=map[i]])?;
                i = map[i] + 1
            }
            let open = (i..ts.len())
                .find(|&a| matches!(ts[a].k, Lb | Semi | Rb))
                .ok_or_else(fail)?;
            if ts[open].k != Lb {
                return Err(fail());
            }
            let end = map[open];
            extend(&mut tail, &ts[i..=end])?;
            i = end + 1;
        }
        extend(&mut v, &tail)?;
        add(&mut v, *ts.last().ok_or_else(fail)?, MAX)?;
        ts = v;
    }
    ts = super::autoload::lower(ts)?;
    let deferred_registry = ts.iter().any(|t| t.k == Namespace);
    if !deferred_registry && has_registry_operations(&ts) {
        ts = registry(&ts)?;
    }
    if ts.windows(2).any(|w| matches!(w[0].k,New|NamespaceSeparator)&&word(w[1].k,b"Deprecated")) &&
       !ts.iter().any(|t|matches!(t.k,Namespace|Class)) {
        let (mut class,_)=super::super::lex_mode(b"<?php final class Deprecated {public readonly ?string $message;public readonly ?string $since;public function __construct(?string $message=null,?string $since=null){$this->message=$message;$this->since=$since;}}",false,true)?;
        class.pop();
        for (i,&t) in ts.iter().enumerate(){
            if t.k==NamespaceSeparator && i>0 && ts[i-1].k==New && word(token(&ts,i+1),b"Deprecated"){continue}
            add(&mut class,t,MAX)?;
        }
        ts=class;
    }
    generators::lower(fibers::lower(extra_arguments(ts)?)?, generators_out)
}

// Frame introspection includes surplus positional arguments. Reuse the
// ordinary rest table only for standalone functions without declared
// parameters. Skip named calls, for which the public signature matters.
fn extra_arguments<'a>(ts:Vec<Token<'a>>)->Result<Vec<Token<'a>>>{
    let reads=|t:&Token<'a>|[b"func_get_args".as_slice(),b"func_get_arg",b"func_num_args"].iter().any(|n|word(t.k,n));
    if ts.windows(2).any(|w|matches!(w[0].k,Name(_)) && w[1].k==Colon){return Ok(ts)}
    let map=pairs(&ts)?;
    let mut extra_calls=Vec::new();
    for (i,w) in ts.windows(3).enumerate(){
        if let Name(id)=w[0].k{
            if w[1].k==Lp && w[2].k!=Rp && (i==0 || !matches!(ts[i-1].k,Function|Member|Scope|New|NullsafeMember)){
                add(&mut extra_calls,id,MAX)?;
            }
        }
    }
    let mut out=Vec::new();
    let mut i=0;
    while i<ts.len(){
        if ts[i].k==Lb{
            extend(&mut out,&ts[i..=map[i]])?;
            i=map[i]+1;
            continue
        }
        if ts[i].k==Function && matches!(token(&ts,i+1),Name(_)) && token(&ts,i+2)==Lp && token(&ts,i+3)==Rp && token(&ts,i+4)==Lb {
            let body=&ts[i+5..map[i+4]];
            let id=name(ts[i+1].k)?;
            let extra_call=extra_calls.iter().any(|n|n.eq_ignore_ascii_case(id));
            if (body.iter().any(reads)||extra_call) && !body.iter().any(|t|word(t.k,b"yield")||matches!(t.k,Function|Fn)){
                extend(&mut out,&ts[i..i+3])?;
                for k in [Ellipsis,Var(b"\0extra")]{add(&mut out,Token{k,pos:ts[i+3].pos},MAX)?}
                i+=3;
            }
        }
        add(&mut out,ts[i],MAX)?;
        i+=1;
    }
    Ok(out)
}
pub(super) fn has_registry_operations(ts: &[Token<'_>]) -> bool {
    ts.iter().any(|t| [b"class_alias".as_slice(), b"trait_exists", b"get_declared_traits",
        b"class_exists", b"interface_exists"].iter().any(|n| word(t.k, n)))
}
pub(super) fn registry<'a>(ts: &[Token<'a>]) -> Result<Vec<Token<'a>>> {
    if ts.iter().any(|t| t.k == Namespace) {
        return Err(fail());
    }
    let map = pairs(ts)?;
    let defs = declarations(ts, &map)?;
    let mut aliases: Vec<(&[u8], &[u8])> = Vec::new();
    let mut v = Vec::new();
    let mut i = 0;
    let mut level = 0usize;
    while i < ts.len() {
        let mut t = ts[i];
        let pos = t.pos;
        if t.k == Lb {
            level += 1
        } else if t.k == Rb {
            level = level.checked_sub(1).ok_or_else(fail)?
        }
        let previous = if i == 0 { Eof } else { ts[i - 1].k };
        if token(ts, i + 1) == Lp && !matches!(previous, Member | Scope | Function | NullsafeMember)
        {
            if word(t.k, b"class_alias") {
                if level != 0
                    || !matches!(previous, Eof | Rb | Semi | NamespaceBoundary)
                    || token(ts, i + 3) != Comma
                    || token(ts, i + 5) != Rp
                    || token(ts, i + 6) != Semi
                    || ts[..i].iter().any(|s| word(s.k, b"goto"))
                {
                    return Err(fail());
                }
                let (Str(from_raw, from_kind), Str(to, to_kind)) = (token(ts, i + 2), token(ts, i + 4)) else {
                    return Err(fail());
                };
                let from_value = super::super::string_literal::decode(from_raw, from_kind, 32768, pos)?;
                let from = from_value.as_bytes();
                let from = from.strip_prefix(b"\\").unwrap_or(from);
                // Rewritten operands borrow the declared spelling. An alias
                // whose spelling needs decoding stays outside this domain.
                let to_value = super::super::string_literal::decode(to, to_kind, 32768, pos)?;
                if to_value.as_bytes() != to { return Err(fail()); }
                let real = if from.eq_ignore_ascii_case(b"stdClass") {
                    b"stdClass".as_slice()
                } else if let Some((_, real)) =
                    aliases.iter().find(|(a, _)| a.eq_ignore_ascii_case(from))
                {
                    *real
                } else {
                    defs.iter()
                        .find(|d| d.id.eq_ignore_ascii_case(from) && d.end < i)
                        .ok_or_else(fail)?
                        .id
                };
                if !crate::execution::classes::class_name(to) {
                    return Err(fail());
                }
                // Declarations in the unconditional class table may precede
                // execution even if they follow this statement in the file.
                let occupied = aliases
                    .iter()
                    .find(|(a, _)| a.eq_ignore_ascii_case(to))
                    .map_or(to, |(_, real)| *real);
                if let Some(previous) = defs.iter().find(|d| d.id.eq_ignore_ascii_case(occupied)) {
                    let origin = defs
                        .iter()
                        .find(|d| d.id.eq_ignore_ascii_case(real))
                        .ok_or_else(fail)?;
                    if origin.is_trait
                        || previous.is_trait
                        || (previous.start > i && previous.open != previous.start + 2)
                    {
                        return Err(fail());
                    }
                    add(
                        &mut v,
                        Token {
                            k: AliasConflict(
                                to,
                                ts[origin.start].k == Interface,
                                ts[origin.start].pos,
                            ),
                            pos,
                        },
                        MAX,
                    )?;
                    i += 6;
                    continue;
                }
                if aliases.iter().any(|(a, _)| a.eq_ignore_ascii_case(to)) {
                    return Err(fail());
                }
                add(&mut aliases, (to, real), 32)?;
                i += 6;
                continue;
            }
            if word(t.k, b"get_declared_traits") && token(ts, i + 2) == Rp {
                add(&mut v, Token { k: Ls, pos }, MAX)?;
                for d in defs.iter().filter(|d| d.is_trait) {
                    add(
                        &mut v,
                        Token {
                            k: NameLiteral(d.id),
                            pos,
                        },
                        MAX,
                    )?;
                    add(&mut v, Token { k: Comma, pos }, MAX)?;
                }
                for &(alias, real) in &aliases {
                    if defs.iter().any(|d| d.is_trait && d.id == real) {
                        add(
                            &mut v,
                            Token {
                                k: FoldedName(alias),
                                pos,
                            },
                            MAX,
                        )?;
                        add(&mut v, Token { k: Comma, pos }, MAX)?;
                    }
                }
                add(&mut v, Token { k: Rs, pos }, MAX)?;
                i += 3;
                continue;
            }
            let traits = word(t.k, b"trait_exists");
            let interfaces = word(t.k, b"interface_exists");
            if (traits || interfaces || word(t.k, b"class_exists")) && token(ts, i + 3) == Rp {
                let decoded;
                let mut key = match token(ts, i + 2) {
                    Str(s, kind) => {
                        decoded = super::super::string_literal::decode(s, kind, 32768, pos)?;
                        let bytes = decoded.as_bytes();
                        bytes.strip_prefix(b"\\").unwrap_or(bytes)
                    }
                    Num(_) => b"",
                    _ => return Err(fail()),
                };
                if let Some((_, real)) = aliases.iter().find(|(n, _)| n.eq_ignore_ascii_case(key)) {
                    key = real
                }
                let d = defs.iter().find(|d| d.id.eq_ignore_ascii_case(key));
                if d.is_none() && !traits && !key.eq_ignore_ascii_case(b"stdClass") {
                    return Err(fail());
                }
                let found = (!traits && !interfaces && key.eq_ignore_ascii_case(b"stdClass"))
                    || d.is_some_and(|d| {
                        d.is_trait == traits && (ts[d.start].k == Interface) == interfaces
                    });
                add(
                    &mut v,
                    Token {
                        k: if found { True } else { False },
                        pos,
                    },
                    MAX,
                )?;
                i += 4;
                continue;
            }
        }
        // Literal callback array in call_user_func[_array]. The class name
        // is resolved at this point; ordinary strings remain unchanged.
        if let Str(key, _) = t.k {
            if previous == Comma || previous == Lp {
                // Rewrite only literal class arguments, never ordinary strings.
                let mut j = i;
                while j > 0 {
                    j -= 1;
                    if ts[j].k == Lp {
                        if j > 0
                            && (word(ts[j - 1].k, b"is_a") || word(ts[j - 1].k, b"is_subclass_of"))
                        {
                            if let Some((_, real)) =
                                aliases.iter().find(|(a, _)| a.eq_ignore_ascii_case(key))
                            {
                                t.k = NameLiteral(real);
                            }
                        }
                        break;
                    }
                    if matches!(ts[j].k, Semi | Lb | Rb | Ls | Rs) {
                        break;
                    }
                    if ts[j].k == Rp {
                        j = map[j];
                    }
                }
            }
            let index = if previous == Ls {
                i.checked_sub(3)
            } else if i >= 2 && previous == Lp && ts[i - 2].k == Array {
                i.checked_sub(4)
            } else {
                None
            };
            if let Some(c) = index {
                if (word(ts[c].k, b"call_user_func") || word(ts[c].k, b"call_user_func_array"))
                    && ts[c + 1].k == Lp
                    && token(ts, i + 1) == Comma
                {
                    if let Some((_, real)) =
                        aliases.iter().find(|(a, _)| a.eq_ignore_ascii_case(key))
                    {
                        t.k = NameLiteral(real)
                    }
                }
            }
        }
        if matches!(previous, New | Extends | Implements | InstanceOf) || token(ts, i + 1) == Scope
        {
            if let Some((_, real)) = aliases.iter().find(|(n, _)| word(t.k, n)) {
                t.k = Name(real)
            }
        }
        add(&mut v, t, MAX)?;
        i += 1;
    }
    Ok(v)
}
impl<'a> Parser<'a> {
    pub(in crate::compiler) fn plan_globals(&mut self) -> Result<()> {
        for i in 0..self.ts.len() {
            if !word(self.ts[i].k, b"global") || !matches!(token(&self.ts, i + 1), Var(_)) {
                continue;
            }
            let mut j = i + 1;
            loop {
                let Var(n) = token(&self.ts, j) else {
                    return Err(fail());
                };
                if n == b"this" {
                    return Err(fail());
                }
                if !self.global_names.contains(&n) {
                    let slot = self.variable(n)?;
                    if slot != self.global_names.len() {
                        return Err(fail());
                    }
                    add(&mut self.global_names, n, CAP)?;
                }
                j += 1;
                if token(&self.ts, j) == Semi {
                    break;
                }
                if token(&self.ts, j) != Comma {
                    return Err(fail());
                }
                j += 1
            }
        }
        Ok(())
    }
    pub(in crate::compiler) fn global_statement(&mut self) -> Result<bool> {
        if !word(self.cur().k, b"global") || !matches!(token(&self.ts, self.at + 1), Var(_)) {
            return Ok(false);
        }
        self.take();
        loop {
            let Var(n) = self.take().k else {
                return Err(fail());
            };
            let root = self
                .global_names
                .iter()
                .position(|x| *x == n)
                .ok_or_else(fail)?;
            let dst = self.variable(n)?;
            self.emit(I::BindGlobal { dst, root })?;
            if self.eat(Semi) {
                break;
            }
            self.expect(Comma)?;
        }
        Ok(true)
    }
}

mod stringable;

// Resolve magic members only in a closed class domain. The actual call still
// checks the receiver, visibility, parameter types and the return contract.
pub(super) fn overload<'a>(ts: Vec<Token<'a>>, php_diagnostics: bool) -> Result<Vec<Token<'a>>> {
    let has = |id: &[u8]| {
        ts.windows(2)
            .any(|w| w[0].k == Function && word(w[1].k, id))
    };
    // Asymmetric visibility requires the runtime scope and the unset bit.
    if php_diagnostics && (has(b"__set") || has(b"__unset"))
        && !has(b"__call") && !has(b"__toString") && !has(b"offsetGet")
        && ts.windows(4).any(|w| matches!(w[0].k, Public|Protected|Private)
            && w[1].k==Lp && word(w[2].k,b"set") && w[3].k==Rp) {
        return Ok(ts);
    }
    // The original pass composes string conversion and __call with property reads.
    if php_diagnostics && ts.iter().any(|t| t.k == Member) && (has(b"__get") || has(b"__isset")) && ![b"__set".as_slice(),b"__call",b"__toString",b"__unset",b"offsetGet"].iter().any(|name| has(name)) {
        return Ok(ts);
    }
    if !has(b"__toString") && !has(b"__call") && (has(b"offsetGet") || has(b"__get") || has(b"__set")) {
        if let Some(lowered)=super::access::lower(&ts)?{return Ok(lowered)}
    }
    let get = has(b"__get");
    let set = has(b"__set");
    let call = has(b"__call");
    let string = has(b"__toString");
    let check = has(b"__isset");
    let remove = has(b"__unset");
    if !get && !set && !call && !string && !check && !remove {
        return Ok(ts);
    }
    let map = pairs(&ts)?;
    let defs = declarations(&ts, &map)?;
    if string && !get && !set && !check && !remove && !call
        && !ts.iter().any(|t|matches!(t.k,Namespace|Update(crate::execution::Op::Concat))) {
        return stringable::lower(&ts,&map,&defs);
    }
    // Declaration-only units still run the class planner and all method
    // contracts. There is no receiver to specialize in this case.
    if defs.len()>1 && !ts.iter().any(|t|matches!(t.k,New|Member|NullsafeMember)) {
        return Ok(ts);
    }
    // Scope resolution needs the inherited method table. Leave dispatch
    // to the expression compiler, including named and nested arguments.
    if call && !get && !set && !string && !check && !remove && ts.windows(2).any(|w|w[0].k==Member && matches!(w[1].k,Var(_)|Lb)){
        return Ok(ts);
    }
    if call
        && !get
        && !set
        && !string
        && !check
        && !remove
        && (defs.len() > 1
            || ts.windows(2).any(|w| {
                w[1].k == Scope
                    && (matches!(w[0].k, Static | Var(_))
                        || word(w[0].k, b"self")
                        || word(w[0].k, b"parent"))
            }))
    {
        return Ok(ts);
    }
    // Runtime dispatch can select the hook on heterogeneous receivers.
    if php_diagnostics && defs.len()>1 && ts.iter().any(|t|t.k==Member)
        && (get || set || check || remove) && !call && !string && !has(b"offsetGet") {
        return Ok(ts);
    }
    if defs.len() != 1
        || ts
            .iter()
            .any(|t| matches!(t.k, Namespace | Extends | Implements))
    {
        return Err(fail());
    }
    let d = defs[0];
    let mut fields = Vec::new();
    let mut methods = Vec::new();
    let mut i = d.open + 1;
    while i < d.end {
        let start = i;
        while i < d.end && modifier(ts[i].k) {
            i += 1
        }
        let hidden = ts[start..i]
            .iter()
            .any(|t| matches!(t.k, Private | Protected));
        if token(&ts, i) == Function {
            let n = name(token(&ts, i + 1))?;
            if n.starts_with(b"__") && hidden {
                return Err(fail());
            }
            if !hidden {
                add(&mut methods, n, 64)?
            }
            let open = (i..d.end).find(|&j| ts[j].k == Lb).ok_or_else(fail)?;
            i = map[open] + 1;
        } else {
            let semi = (i..d.end).find(|&j| ts[j].k == Semi).ok_or_else(fail)?;
            if !hidden {
                for t in &ts[i..semi] {
                    if let Var(n) = t.k {
                        add(&mut fields, n, 64)?
                    }
                }
            }
            i = semi + 1
        }
    }
    let mut out = Vec::new();
    let mut objects: Vec<&'a [u8]> = Vec::new();
    let mut used = false;
    let mut i = 0;
    while i < ts.len() {
        if i == d.start {
            extend(&mut out, &ts[i..=d.end])?;
            i = d.end + 1;
            continue;
        }
        let t = ts[i];
        let pos = t.pos;
        let prev = if i == 0 { Eof } else { ts[i - 1].k };
        if matches!(t.k, Isset | Unset | Empty)
            && token(&ts, i + 1) == Lp
            && token(&ts, i + 3) == Member
            && token(&ts, i + 5) == Rp
        {
            if let (Var(v), Name(key)) = (token(&ts, i + 2), token(&ts, i + 4)) {
                if objects.contains(&v)
                    && !fields.contains(&key)
                    && ((t.k == Unset && remove)
                        || (t.k != Unset && check && (t.k != Empty || get)))
                {
                    let method = if t.k == Unset {
                        b"__unset".as_slice()
                    } else {
                        b"__isset"
                    };
                    if t.k == Empty {
                        for k in [Lp, Not] {
                            add(&mut out, Token { k, pos }, MAX)?
                        }
                    }
                    if t.k == Isset {
                        for k in [Not, Not] {
                            add(&mut out, Token { k, pos }, MAX)?
                        }
                    }
                    for k in [Var(v), Member, Name(method), Lp, NameLiteral(key), Rp] {
                        add(&mut out, Token { k, pos }, MAX)?
                    }
                    if t.k == Empty {
                        for k in [
                            Or,
                            Not,
                            Var(v),
                            Member,
                            Name(b"__get"),
                            Lp,
                            NameLiteral(key),
                            Rp,
                            Rp,
                        ] {
                            add(&mut out, Token { k, pos }, MAX)?
                        }
                    }
                    i += 6;
                    used = true;
                    continue;
                }
            }
        }
        if call
            && (word(t.k, b"call_user_func") || word(t.k, b"call_user_func_array"))
            && token(&ts, i + 1) == Lp
        {
            let start = if token(&ts, i + 2) == Ls {
                i + 2
            } else if token(&ts, i + 2) == Array && token(&ts, i + 3) == Lp {
                i + 3
            } else {
                return Err(fail());
            };
            let stop = map[start];
            let end = map[i + 1];
            if let [Token {
                k: Str(owner, _), ..
            }, Token { k: Comma, .. }, Token { k: Str(key, _), .. }] = &ts[start + 1..stop]
            {
                if owner.eq_ignore_ascii_case(d.id)
                    && crate::execution::classes::identifier(key)
                    && word(t.k, b"call_user_func")
                    && has(b"__callStatic")
                    && !methods.iter().any(|n| n.eq_ignore_ascii_case(key))
                {
                    for k in [Name(d.id), Scope, Name(key), Lp] {
                        add(&mut out, Token { k, pos }, MAX)?
                    }
                    if stop + 1 < end {
                        if token(&ts, stop + 1) != Comma {
                            return Err(fail());
                        }
                        extend(&mut out, &ts[stop + 2..end])?;
                    }
                    add(&mut out, Token { k: Rp, pos }, MAX)?;
                    i = end + 1;
                    used = true;
                    continue;
                }
            }
            if let [Token { k: Var(v), .. }, Token { k: Comma, .. }, Token { k: Str(key, _), .. }] =
                &ts[start + 1..stop]
            {
                if objects.contains(v)
                    && !methods.iter().any(|n| n.eq_ignore_ascii_case(key))
                    && crate::execution::classes::identifier(key)
                {
                    for k in [Var(v), Member, Name(b"__call"), Lp, NameLiteral(key), Comma] {
                        add(&mut out, Token { k, pos }, MAX)?
                    }
                    let array = word(t.k, b"call_user_func_array");
                    if !array {
                        add(&mut out, Token { k: Ls, pos }, MAX)?
                    }
                    if stop + 1 < end {
                        if token(&ts, stop + 1) != Comma {
                            return Err(fail());
                        }
                        extend(&mut out, &ts[stop + 2..end])?;
                    } else if array {
                        return Err(fail());
                    }
                    if !array {
                        add(&mut out, Token { k: Rs, pos }, MAX)?
                    }
                    add(&mut out, Token { k: Rp, pos }, MAX)?;
                    i = end + 1;
                    used = true;
                    continue;
                }
            }
        }
        if let Var(v) = t.k {
            if token(&ts, i + 1) == Assign {
                objects.retain(|x| *x != v);
                if token(&ts, i + 2) == New && word(token(&ts, i + 3), d.id) {
                    add(&mut objects, v, 64)?
                }
            }
            if objects.contains(&v) {
                if string
                    && token(&ts, i + 1) == Update(crate::execution::Op::Concat)
                    && matches!(token(&ts,i+2),Var(rhs) if objects.contains(&rhs))
                    && token(&ts, i + 3) == Semi
                {
                    for k in [
                        t.k,
                        Assign,
                        t.k,
                        Member,
                        Name(b"__toString"),
                        Lp,
                        Rp,
                        Dot,
                        ts[i + 2].k,
                        Member,
                        Name(b"__toString"),
                        Lp,
                        Rp,
                    ] {
                        add(&mut out, Token { k, pos }, MAX)?
                    }
                    objects.retain(|x| *x != v);
                    i += 3;
                    used = true;
                    continue;
                }
                if string
                    && (matches!(
                        prev,
                        Dot | Echo | Print | Cast(crate::execution::CastKind::String)
                    ) || token(&ts, i + 1) == Dot || (i>=2 && prev==Lp && token(&ts,i+1)==Rp &&
                        matches!(token(&ts,i-2),Name(n) if [b"strtoupper".as_slice(),b"strtolower",b"strval",b"strlen"].iter().any(|name|n.eq_ignore_ascii_case(name)))))
                    && !matches!(token(&ts, i + 1), Member | NullsafeMember | Ls)
                {
                    for k in [t.k, Member, Name(b"__toString"), Lp, Rp] {
                        add(&mut out, Token { k, pos }, MAX)?
                    }
                    used = true;
                    i += 1;
                    continue;
                }
                if token(&ts, i + 1) == Member {
                    let key = match token(&ts, i + 2) {
                        Name(k) => k,
                        Var(n)
                            if token(&ts, i + 3) == Lp
                                && call
                                && i >= 4
                                && ts[i - 4].k == Var(n)
                                && ts[i - 3].k == Assign
                                && ts[i - 1].k == Semi
                                && (i == 4 || matches!(ts[i - 5].k, Semi | Rb)) =>
                        {
                            let Str(k, _) = ts[i - 2].k else {
                                return Err(fail());
                            };
                            if !crate::execution::classes::identifier(k) || k.starts_with(b"__") {
                                return Err(fail());
                            }
                            k
                        }
                        _ => return Err(fail()),
                    };
                    let next = token(&ts, i + 3);
                    let mut emit = |ks: &[K<'a>]| -> Result<()> {
                        for &k in ks {
                            add(&mut out, Token { k, pos }, MAX)?
                        }
                        Ok(())
                    };
                    if next == Lp && call && !methods.iter().any(|n| n.eq_ignore_ascii_case(key)) {
                        let end = map[i + 3];
                        if ts[i + 4..end]
                            .iter()
                            .any(|t| matches!(t.k, Colon | Amp | Ellipsis))
                        {
                            return Err(fail());
                        }
                        emit(&[
                            t.k,
                            Member,
                            Name(b"__call"),
                            Lp,
                            NameLiteral(key),
                            Comma,
                            Ls,
                        ])?;
                        extend(&mut out, &ts[i + 4..end])?;
                        for k in [Rs, Rp] {
                            add(&mut out, Token { k, pos }, MAX)?
                        }
                        i = end + 1;
                        used = true;
                        continue;
                    }
                    if next != Lp && !fields.contains(&key) && !matches!(prev, Amp | Inc | Dec) {
                        if get
                            && matches!(
                                next,
                                Semi | Comma
                                    | Rp
                                    | Rs
                                    | Dot
                                    | Add
                                    | Sub
                                    | Mul
                                    | Div
                                    | Eq
                                    | LooseEq
                                    | As
                            )
                        {
                            emit(&[t.k, Member, Name(b"__get"), Lp, NameLiteral(key), Rp])?;
                            i += 3;
                            used = true;
                            continue;
                        }
                        if set && next == Assign && matches!(prev, Semi | Eof | Rb | Silence) {
                            let end = (i + 4..ts.len())
                                .find(|&j| ts[j].k == Semi)
                                .ok_or_else(fail)?;
                            emit(&[t.k, Member, Name(b"__set"), Lp, NameLiteral(key), Comma])?;
                            extend(&mut out, &ts[i + 4..end])?;
                            add(&mut out, Token { k: Rp, pos }, MAX)?;
                            i = end;
                            used = true;
                            continue;
                        }
                    }
                }
            }
        }
        add(&mut out, t, MAX)?;
        i += 1;
    }
    if !used && !call {
        return Err(fail());
    }
    Ok(out)
}
