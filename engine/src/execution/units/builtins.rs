use super::*;
impl Request {
    fn merge_recursive(&mut self, args: &[V], depth: usize) -> R<V> {
        if depth > 32 {
            return Err("recursive merge depth".into());
        }
        let mut out = self.array();
        for arg in args {
            for (k, v) in values(arg)? {
                self.work = self.work.checked_sub(1).ok_or("recursive merge limit")?;
                let k = key(&k)?;
                if k.as_int().is_some() {
                    out.append(v).map_err(|_| "append")?;
                    continue;
                }
                let value = if let Some(old) = out.get(&k) {
                    let array = |v: &V| {
                        if matches!(v, V::Array(_)) {
                            Ok(v.share())
                        } else {
                            self.list(&[v.share()])
                        }
                    };
                    self.merge_recursive(&[array(old)?, array(&v)?], depth + 1)?
                } else {
                    v
                };
                out.set(k, value).map_err(|_| "merge")?;
            }
        }
        Ok(V::Array(out))
    }
    fn export_value(&self, v: &V, depth: usize) -> R<String> {
        if depth > 32 {
            return Err("export depth".into());
        }
        match v {
            V::Object(o) if self.is_a(&self.object_class(v)?, "UnitEnum") => {
                let label = self
                    .heap
                    .property(*o, b"name")
                    .map_err(|_| "enum name")?
                    .ok_or("case name")?;
                Ok(format!("\\{}::{}", self.object_class(v)?, string(label)?))
            }
            V::Int(n) => Ok(n.to_string()),
            V::Bool(n) => Ok(n.to_string()),
            V::Null => Ok("NULL".into()),
            V::Bytes(_) => Ok(format!(
                "'{}'",
                string(v)?.replace('\\', "\\\\").replace('\'', "\\'")
            )),
            V::Array(_) => {
                let space = "  ".repeat(depth);
                let mut out = String::from("array (\n");
                for (key, item) in values(v)? {
                    let sep = if matches!(item, V::Object(_) | V::Array(_)) {
                        format!("\n{space}  ")
                    } else {
                        String::new()
                    };
                    out.push_str(&format!(
                        "{space}  {} => {sep}{},\n",
                        self.export_value(&key, depth + 1)?,
                        self.export_value(&item, depth + 1)?
                    ));
                    if out.len() > OUTPUT_LIMIT {
                        return Err("export limit".into());
                    }
                }
                Ok(format!("{out}{space})"))
            }
            _ => Err("unsupported export".into()),
        }
    }
    fn hex(data: &[u8]) -> R<V> {
        if data.len() > OUTPUT_LIMIT / 2 {
            return Err("encoding length".into());
        }
        let mut out = String::with_capacity(data.len() * 2);
        let hex = b"0123456789abcdef";
        for b in data {
            out.push(hex[(b >> 4) as usize] as char);
            out.push(hex[(b & 15) as usize] as char);
        }
        text(&out)
    }

    pub(super) fn finish_buffer(&mut self, clean: bool) -> R<V> {
        if self.in_buffer {
            return Err("recursive output handler".into());
        }
        let (start, cb) = self.buffers.pop().ok_or("missing output buffer")?;
        let input = V::Bytes(
            ByteString::from_bytes(&self.output[start..], OUTPUT_LIMIT)
                .map_err(|_| "buffer length")?,
        );
        self.output.truncate(start);
        let v = if matches!(cb, V::Null) {
            V::Bool(false)
        } else {
            self.in_buffer = true;
            let result = self.invoke(&cb, vec![input.share(), V::Int(if clean { 11 } else { 9 })]);
            self.in_buffer = false;
            self.output.truncate(start);
            result?
        };
        if !clean {
            let result = match v {
                V::Bool(false) => input.share(),
                V::Bytes(_) => v,
                _ => text(&string(&v)?)?,
            };
            if let V::Bytes(bytes) = result {
                crate::memory::reserve(&mut self.output, bytes.as_bytes().len(), OUTPUT_LIMIT)
                    .map_err(|_| "flush limit")?;
                self.output.extend(bytes.as_bytes());
            }
        }
        Ok(input)
    }
    fn uri(&self, input: &str, validate: bool) -> R<V> {
        let mut result = self.array();
        let mut add = |k: &str, v: V| {
            result
                .set(Key::bytes(k.as_bytes()), v)
                .map_err(|_| "URL fields")
        };
        let (rest, fragment) = input
            .split_once('#')
            .map_or((input, None), |(a, b)| (a, Some(b)));
        let (mut path, query) = rest
            .split_once('?')
            .map_or((rest, None), |(a, b)| (a, Some(b)));
        let mut authority = path.strip_prefix("//");
        if let Some((scheme, tail)) = path.split_once("://").filter(|(p, _)| !p.contains('/')) {
            if !scheme.starts_with(|c: char| c.is_ascii_alphabetic())
                || !scheme
                    .bytes()
                    .all(|x| x.is_ascii_alphanumeric() || b"+-.".contains(&x))
            {
                return Ok(V::Bool(false));
            }
            if validate && !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https") {
                return Err("unsupported validation scheme".into());
            }
            add("scheme", text(scheme)?)?;
            authority = Some(tail);
        } else if validate {
            return Ok(V::Bool(false));
        } else if path.split('/').next().is_some_and(|s| s.contains(':')) {
            return Err("non-hierarchical URL".into());
        }
        if let Some(tail) = authority {
            let pos = tail.find('/').unwrap_or(tail.len());
            let server = &tail[..pos];
            path = &tail[pos..];
            let (login, addr) = server
                .rsplit_once('@')
                .map_or((None, server), |(a, b)| (Some(a), b));
            let (host, port) = if addr.ends_with(']') {
                (addr, None)
            } else {
                addr.rsplit_once(':')
                    .map_or((addr, None), |(a, b)| (a, Some(b)))
            };
            if host.is_empty() {
                return Ok(V::Bool(false));
            }
            if validate {
                let ipv6 = host
                    .strip_prefix('[')
                    .and_then(|h| h.strip_suffix(']'))
                    .is_some_and(|v| v.parse::<std::net::Ipv6Addr>().is_ok());
                if !input.is_ascii()
                    || input.bytes().any(|x| x <= 32 || x == 127)
                    || (!ipv6
                        && (host.len() > 253
                            || host.trim_end_matches('.').split('.').any(|label| {
                                label.is_empty()
                                    || label.len() > 63
                                    || label.starts_with('-')
                                    || label.ends_with('-')
                                    || !label
                                        .bytes()
                                        .all(|x| x.is_ascii_alphanumeric() || x == b'-')
                            })))
                {
                    return Ok(V::Bool(false));
                }
            }
            add("host", text(host)?)?;
            if let Some(port) = port.filter(|p| !p.is_empty()) {
                let Ok(n) = port.parse::<u16>() else {
                    return Ok(V::Bool(false));
                };
                add("port", V::Int(n.into()))?;
            }
            if let Some(userinfo) = login {
                let (user, pass) = userinfo
                    .split_once(':')
                    .map_or((userinfo, None), |(a, b)| (a, Some(b)));
                add("user", text(user)?)?;
                if let Some(pass) = pass {
                    add("pass", text(pass)?)?;
                }
            }
        }
        if validate {
            return text(input);
        }
        if !path.is_empty() || input.is_empty() {
            add("path", text(path)?)?;
        }
        if let Some(q) = query {
            add("query", text(q)?)?;
        }
        if let Some(f) = fragment {
            add("fragment", text(f)?)?;
        }
        Ok(V::Array(result))
    }
    fn replace_nested(&mut self, base: &mut PhpArray, other: &V, depth: usize) -> R<()> {
        if depth > 32 {
            return Err("array replace depth".into());
        }
        self.enter(1)?;
        for (k, v) in values(other)? {
            let k = key(&k)?;
            let next = match (base.get(&k).map(V::share), &v) {
                (Some(V::Array(mut old)), V::Array(_)) => {
                    self.replace_nested(&mut old, &v, depth + 1)?;
                    V::Array(old)
                }
                _ => v,
            };
            self.work = self.work.checked_sub(1).ok_or("array replace work")?;
            base.set(k, next).map_err(|_| "array replace size")?;
        }
        self.depth -= 1;
        Ok(())
    }
    fn has_function(&self, id: &str) -> bool {
        self.functions.contains_key(id)
            || super::super::Sequence::named(id.as_bytes()).is_some_and(|op| !op.mutates())
            || matches!(
                id,
                "function_exists"
                    | "get_resource_type"
                    | "stream_isatty"
                    | "iterator_count"
                    | "iterator_to_array"
                    | "range"
                    | "array_walk"
                    | "glob"
                    | "extract"
                    | "array_merge_recursive"
                    | "preg_split"
                    | "preg_quote"
                    | "call_user_func_array"
                    | "var_dump"
                    | "print_r"
                    | "class_exists"
                    | "interface_exists"
                    | "trait_exists"
                    | "property_exists"
                    | "get_class_vars"
                    | "method_exists"
                    | "is_callable"
                    | "is_string"
                    | "is_bool"
                    | "is_object"
                    | "is_int"
                    | "is_null"
                    | "is_array"
                    | "is_resource"
                    | "spl_autoload_register"
                    | "spl_autoload_unregister"
                    | "spl_autoload_functions"
                    | "fopen"
                    | "fread"
                    | "fwrite"
                    | "fstat"
                    | "feof"
                    | "rewind"
                    | "ftell"
                    | "stream_get_contents"
                    | "stream_get_meta_data"
                    | "strlen"
                    | "dirname"
                    | "header"
                    | "headers_sent"
                    | "http_response_code"
                    | "call_user_func"
                    | "preg_match"
                    | "preg_match_all"
                    | "preg_replace_callback"
                    | "str_replace"
                    | "strtolower"
                    | "substr"
                    | "trim"
                    | "sprintf"
                    | "printf"
                    | "array_reduce"
                    | "enum_exists"
                    | "gmdate"
                    | "date"
                    | "ucfirst"
                    | "lcfirst"
                    | "htmlspecialchars"
                    | "strip_tags"
                    | "token_get_all"
                    | "file_get_contents"
                    | "md5"
                    | "bin2hex"
                    | "array_is_list"
                    | "array_map"
                    | "array_filter"
                    | "number_format"
                    | "mb_strlen"
                    | "mb_strpos"
                    | "mb_substr"
                    | "array_unique"
                    | "error_reporting"
                    | "ini_get"
                    | "ini_set"
                    | "realpath"
                    | "define"
                    | "defined"
                    | "constant"
                    | "file_exists"
                    | "is_file"
                    | "is_dir"
                    | "ob_start"
                    | "ob_get_clean"
            )
    }
    pub(super) fn callable(&self, v: &V) -> bool {
        match v {
            V::Object(id) => {
                self.named_callbacks.contains_key(id)
                    || self.closures.contains_key(id)
                    || self
                        .objects
                        .get(id)
                        .is_some_and(|n| self.method(n, "__invoke").is_some())
            }
            V::Array(a) => match (a.get(&Key::int(0)), a.get(&Key::int(1))) {
                (Some(target), Some(m)) => self
                    .object_class(target)
                    .ok()
                    .zip(string(m).ok())
                    .is_some_and(|(c, m)| self.method(&c, &m).is_some()),
                _ => false,
            },
            V::Bytes(_) => string(v).is_ok_and(|n| self.has_function(&n.to_ascii_lowercase())),
            _ => false,
        }
    }
    pub(super) fn named(&mut self, f: &Frame, name: &str, args: Vec<V>) -> R<V> {
        let imported = f.ctx.imported_functions.get(name);
        let name = imported.map_or(name, String::as_str);
        let local = if imported.is_some() {
            name.to_ascii_lowercase()
        } else {
            qualify(&f.ctx.ns, name).to_ascii_lowercase()
        };
        if let Some(fun) = self
            .functions
            .get(&local)
            .or_else(|| self.functions.get(&name.to_ascii_lowercase()))
        {
            return self.call(fun.clone(), "", None, args);
        }
        let get = |i| {
            args.get(i)
                .ok_or_else(|| format!("{name} missing argument {i}"))
        };
        let strarg = |i| string(get(i)?);
        let int = |i| match get(i)? {
            V::Int(n) => Ok(*n),
            _ => Err("expected integer".to_string()),
        };
        let lower = name.to_ascii_lowercase();
        let name = lower.as_str();
        match lower.as_str() {
            "max" | "min" if args.len() >= 2 => {
                let mut best = &args[0];
                for candidate in &args[1..] {
                    let higher = if matches!(candidate, V::Bool(_)) || matches!(best, V::Bool(_)) {
                        if name == "max" {
                            yes(candidate)? > yes(best)?
                        } else {
                            yes(candidate)? < yes(best)?
                        }
                    } else {
                        yes(&expr::binary(
                            if name == "max" { ">" } else { "<" },
                            candidate,
                            best,
                        )?)?
                    };
                    if higher {
                        best = candidate
                    }
                }
                Ok(best.share())
            }
            "range" if (2..=3).contains(&args.len()) => {
                let (mut n, last) = (int(0)?, int(1)?);
                let step = if args.len() == 3 { int(2)? } else { 1 };
                if step <= 0 || n.abs_diff(last) / step as u64 >= 65536 {
                    return Err("integer range limit".into());
                }
                let mut a = self.array();
                loop {
                    a.append(V::Int(n)).map_err(|_| "range size")?;
                    if n.abs_diff(last) < step as u64 {
                        break;
                    }
                    n += if n < last { step } else { -step };
                }
                Ok(V::Array(a))
            }
            "array_reduce" if (2..=3).contains(&args.len()) => {
                let mut carry = args.get(2).map_or(V::Null, V::share);
                for (_, item) in values(get(0)?)? {
                    carry = self.invoke(get(1)?, vec![carry, item])?
                }
                Ok(carry)
            }
            "var_export" => {
                let out = self.export_value(get(0)?, 0)?;
                if args.len() > 1 && yes(get(1)?)? {
                    return text(&out);
                }
                crate::memory::reserve(&mut self.output, out.len(), OUTPUT_LIMIT)
                    .map_err(|_| "output limit")?;
                self.output.extend(out.as_bytes());
                Ok(V::Null)
            }
            "var_dump" => {
                get(0)?;
                for value in &args {
                    super::super::var_dump::append_runtime(
                        &mut self.output,
                        value,
                        OUTPUT_LIMIT,
                        &self.heap,
                        &Names(&self.objects, &self.classes, &self.object_maps),
                    )
                    .map_err(|_| "cannot dump this value")?;
                }
                Ok(V::Null)
            }
            "print_r" => {
                let ret = args.len() > 1 && yes(get(1)?)?;
                super::super::var_dump::print_with_names(
                    &mut self.output,
                    get(0)?,
                    ret,
                    OUTPUT_LIMIT,
                    OUTPUT_LIMIT,
                    &self.heap,
                    None,
                    &[],
                    &mut self.work,
                    Some(&Names(&self.objects, &self.classes, &self.object_maps)),
                )
                .map_err(|_| "cannot print this value".into())
            }
            "spl_autoload_register" | "spl_autoload_unregister" => {
                let cb = get(0)?;
                if !self.callable(cb) {
                    return Err("invalid autoloader".into());
                }
                let found = self.stack.iter().position(|v| same(v, cb));
                if lower == "spl_autoload_unregister" {
                    if let Some(i) = found {
                        self.stack.remove(i);
                    }
                    return Ok(V::Bool(found.is_some()));
                }
                if found.is_none() {
                    if self.stack.len() >= 32 {
                        return Err("loader limit".into());
                    }
                    if args.len() > 2 && yes(get(2)?)? {
                        self.stack.insert(0, cb.share())
                    } else {
                        self.stack.push(cb.share())
                    }
                }
                Ok(V::Bool(true))
            }
            "spl_autoload_functions" => self.list(&self.stack),
            "call_user_func" => self.invoke(get(0)?, args.iter().skip(1).map(V::share).collect()),
            "call_user_func_array" => self.invoke(
                get(0)?,
                values(get(1)?)?.into_iter().map(|(_, v)| v).collect(),
            ),
            "class_alias" if (2..=3).contains(&args.len()) => {
                let base = strarg(0)?;
                if args.len() == 2 || yes(get(2)?)? {
                    self.autoload(&base)?
                }
                let alias = strarg(1)?.to_ascii_lowercase();
                if self.known(&alias) {
                    return Err("alias already in use".into());
                }
                let decl = self
                    .classes
                    .get(&base.to_ascii_lowercase())
                    .ok_or("unknown alias origin")?;
                self.aliases.insert(alias, decl.declared.clone());
                Ok(V::Bool(true))
            }
            "class_exists" | "interface_exists" | "trait_exists" | "enum_exists" => {
                let c = strarg(0)?.trim_start_matches('\\').to_string();
                if args.len() < 2 || yes(get(1)?)? {
                    self.autoload(&c)?
                }
                let target = lower.trim_end_matches("_exists");
                Ok(V::Bool(
                    self.classes.get(&c.to_ascii_lowercase()).map_or_else(
                        || target == "class" && self.known(&c),
                        |x| x.kind == target || x.kind == "enum" && target == "class",
                    ),
                ))
            }
            "function_exists" => {
                let id = strarg(0)?.trim_start_matches('\\').to_ascii_lowercase();
                Ok(V::Bool(self.has_function(&id)))
            }
            "get_class_vars" => {
                let name = strarg(0)?;
                let name = name.trim_start_matches('\\');
                self.autoload(name)?;
                let key = name.to_ascii_lowercase();
                let id = self.aliases.get(&key).map_or(key, |v| v.to_ascii_lowercase());
                if !self.classes.contains_key(&id) {
                    return self.raise_error(format!(
                        "get_class_vars(): Argument #1 ($class) must be a valid class name, {name} given"
                    ));
                }
                let mut hierarchy = Vec::new();
                let mut owner = id;
                loop {
                    let c = self.classes.get(&owner).ok_or("unknown class")?;
                    hierarchy.push(c);
                    if c.base.is_empty() {
                        break;
                    }
                    if hierarchy.len() > self.classes.len() {
                        return Err("cyclic inheritance".into());
                    }
                    owner = c.base.to_ascii_lowercase();
                }
                let caller = &f.ctx.class;
                let mut result = self.array();
                for stat in [false, true] {
                    let mut seen = HashSet::new();
                    for c in &hierarchy {
                        let (order, values) = if stat {
                            (&c.static_order, &c.statics)
                        } else {
                            (&c.field_order, &c.fields)
                        };
                        for k in order {
                            let visible = match c.visibility.get(k).map(String::as_str) {
                                Some("private") => caller.eq_ignore_ascii_case(&c.declared),
                                Some("protected") => !caller.is_empty()
                                    && (self.is_a(caller, &c.declared) || self.is_a(&c.declared, caller)),
                                _ => true,
                            };
                            if visible && seen.insert(k) {
                                let value = if stat {
                                    c.static_defaults.get(k).or_else(|| values.get(k))
                                } else {
                                    values.get(k)
                                }.ok_or("property metadata")?;
                                result.set(Key::bytes(k.as_bytes()), value.share())
                                    .map_err(|_| "property count")?;
                            }
                        }
                    }
                }
                Ok(V::Array(result))
            }
            "property_exists" => {
                let target = get(0)?;
                let prop = strarg(1)?;
                let name = self.object_class(target)?;
                self.autoload(&name)?;
                let mut id = name.to_ascii_lowercase();
                while let Some(c) = self.classes.get(&id) {
                    if (c.fields.contains_key(&prop) || c.statics.contains_key(&prop))
                        && (id == name.to_ascii_lowercase()
                            || c.visibility.get(&prop).is_none_or(|v| v != "private")
                            || f.ctx.class.eq_ignore_ascii_case(&id))
                    {
                        return Ok(V::Bool(true));
                    }
                    id = c.base.to_ascii_lowercase();
                }
                Ok(V::Bool(
                    matches!(target,V::Object(o) if self.heap.property(*o,prop.as_bytes()).is_ok_and(|v|v.is_some())),
                ))
            }
            "is_a" | "is_subclass_of" => {
                let allow = if args.len() > 2 {
                    yes(get(2)?)?
                } else {
                    name == "is_subclass_of"
                };
                let class = match get(0)? {
                    V::Object(_) => self.object_class(get(0)?)?,
                    V::Bytes(_) if allow => strarg(0)?,
                    _ => return Ok(V::Bool(false)),
                };
                if allow {
                    self.autoload(&class)?
                }
                let parent = strarg(1)?;
                Ok(V::Bool(
                    self.is_a(&class, &parent)
                        && (name == "is_a" || !class.eq_ignore_ascii_case(&parent)),
                ))
            }
            "method_exists" => Ok(V::Bool(
                self.method(&self.object_class(get(0)?)?, &strarg(1)?)
                    .is_some(),
            )),
            "is_callable" => Ok(V::Bool(self.callable(get(0)?))),
            "spl_object_id" | "spl_object_hash" => {
                let V::Object(o) = get(0)? else {
                    return Err("expected object".into());
                };
                let handle = self
                    .heap
                    .object_display_handle(*o)
                    .map_err(|_| "object id")?;
                if name == "spl_object_id" {
                    Ok(V::Int(handle as i64))
                } else {
                    text(&format!("{handle:016x}0000000000000000"))
                }
            }
            "gmdate" | "date" if (1..=2).contains(&args.len()) => utc::format(
                &strarg(0)?,
                if matches!(args.get(1), None | Some(V::Null)) {
                    (utc::now()?.0, 0)
                } else {
                    (int(1)?, 0)
                },
            ),
            "time" if args.is_empty() => Ok(V::Int(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_err(|_| "system time")?
                    .as_secs() as i64,
            )),
            "iterator_to_array" | "iterator_count" => {
                let mut it = self.cursor(get(0)?.share(), false)?;
                let keep = args.len() < 2 || yes(get(1)?)?;
                let mut out = self.array();
                let mut count = 0i64;
                while let Some((k, v)) = self.pull(&mut it, None)? {
                    count += 1;
                    if name == "iterator_count" {
                        continue;
                    }
                    if keep {
                        out.set(key(&k)?, v).map_err(|_| "iterator size")?;
                    } else {
                        out.append(v).map_err(|_| "iterator size")?;
                    }
                }
                if name == "iterator_count" {
                    Ok(V::Int(count))
                } else {
                    Ok(V::Array(out))
                }
            }
            "is_iterable" => Ok(V::Bool(
                matches!(get(0)?, V::Array(_))
                    || matches!(get(0)?,V::Object(o) if self.objects.get(o).is_some_and(|n|self.is_a(n,"Traversable"))),
            )),
            "strcspn" | "strspn" if (2..=4).contains(&args.len()) => {
                let (V::Bytes(v), V::Bytes(mask)) = (get(0)?, get(1)?) else {
                    return Err("span strings".into());
                };
                let mut table = [false; 256];
                for byte in mask.as_bytes() {
                    table[*byte as usize] = true
                }
                let n = v.len() as i64;
                let offset = if args.len() > 2 { int(2)? } else { 0 };
                let start = if offset < 0 {
                    (n + offset).max(0)
                } else {
                    offset.min(n)
                };
                let len = if args.len() == 4 && !matches!(get(3)?, V::Null) {
                    int(3)?
                } else {
                    n
                };
                let end = if len < 0 {
                    (n + len).max(start)
                } else {
                    start.saturating_add(len).min(n)
                };
                Ok(V::Int(
                    v.as_bytes()[start as usize..end as usize]
                        .iter()
                        .take_while(|v| table[**v as usize] == (name == "strspn"))
                        .count() as i64,
                ))
            }
            "ord" if args.len() == 1 => {
                let V::Bytes(v) = get(0)? else {
                    return Err("byte required".into());
                };
                Ok(V::Int(v.as_bytes().first().copied().unwrap_or(0) as i64))
            }
            "str_repeat" if args.len() == 2 => {
                let V::Bytes(v) = get(0)? else {
                    return Err("repeat string".into());
                };
                let n = usize::try_from(int(1)?).map_err(|_| "negative repetition")?;
                if v.len() == 0 {
                    return text("");
                }
                if n > OUTPUT_LIMIT / v.len() {
                    return Err("repeat limit".into());
                }
                Ok(V::Bytes(
                    ByteString::from_bytes(&v.as_bytes().repeat(n), OUTPUT_LIMIT)
                        .map_err(|_| "repeat length")?,
                ))
            }
            "is_float" | "is_double" => Ok(V::Bool(matches!(get(0)?, V::Float(_)))),
            "is_scalar" => Ok(V::Bool(matches!(
                get(0)?,
                V::Int(_) | V::Bytes(_) | V::Float(_) | V::Bool(_)
            ))),
            "is_array" => Ok(V::Bool(matches!(get(0)?, V::Array(_)))),
            "is_string" => Ok(V::Bool(matches!(get(0)?, V::Bytes(_)))),
            "is_object" => Ok(V::Bool(
                matches!(get(0)?, V::Object(id) if !self.streams.contains_key(id)),
            )),
            "is_null" => Ok(V::Bool(matches!(get(0)?, V::Null))),
            "is_bool" => Ok(V::Bool(matches!(get(0)?, V::Bool(_)))),
            "is_int" => Ok(V::Bool(matches!(get(0)?, V::Int(_)))),
            "ob_start" => {
                if args.len() > 1 || self.buffers.len() >= 32 || self.in_buffer {
                    return Err("buffer options".into());
                }
                let callback = args.first().map_or(V::Null, V::share);
                if !matches!(callback, V::Null) && !self.callable(&callback) {
                    return Err("buffer callback".into());
                }
                self.buffers.push((self.output.len(), callback));
                Ok(V::Bool(true))
            }
            "ob_get_level" => Ok(V::Int(
                self.buffers.len() as i64 + i64::from(self.in_buffer),
            )),
            "ob_get_length" => Ok(self.buffers.last().map_or(V::Bool(false), |(i, _)| {
                V::Int((self.output.len() - i) as i64)
            })),
            "ob_get_clean" | "ob_get_flush" | "ob_end_clean" | "ob_end_flush"
            | "ob_get_contents" => {
                let Some((i, _)) = self.buffers.last() else {
                    return Ok(V::Bool(false));
                };
                if name == "ob_get_contents" {
                    return Ok(V::Bytes(
                        ByteString::from_bytes(&self.output[*i..], OUTPUT_LIMIT)
                            .map_err(|_| "output limit")?,
                    ));
                }
                let v = self.finish_buffer(name.ends_with("_clean"))?;
                if name.starts_with("ob_end") {
                    Ok(V::Bool(true))
                } else {
                    Ok(v)
                }
            }
            "trim" | "ltrim" | "rtrim" => {
                let a = strarg(0)?;
                let chars = if args.len() > 1 {
                    strarg(1)?
                } else {
                    " \n\r\t\0\x0b".to_owned()
                };
                let test = |c: char| chars.contains(c);
                text(match name {
                    "trim" => a.trim_matches(test),
                    "ltrim" => a.trim_start_matches(test),
                    _ => a.trim_end_matches(test),
                })
            }
            "preg_match" if args.len() == 2 => self.pattern(&args, false),
            "preg_quote" if (1..=2).contains(&args.len()) => {
                let delim = if args.len() == 2 {
                    strarg(1)?.chars().next()
                } else {
                    None
                };
                let mut out = String::new();
                for c in strarg(0)?.chars() {
                    if c == '\0' {
                        out.push_str("\\000");
                        continue;
                    }
                    if r".\+*?[^]$(){}=!<>|:-#".contains(c) || Some(c) == delim {
                        out.push('\\')
                    }
                    out.push(c)
                }
                text(&out)
            }
            "mb_strtolower" | "mb_strtoupper"
                if args.len() == 1 || strarg(1)?.eq_ignore_ascii_case("UTF-8") =>
            {
                let v = strarg(0)?;
                text(&if name == "mb_strtolower" {
                    v.to_lowercase()
                } else {
                    v.to_uppercase()
                })
            }
            "preg_replace" if args.len() == 3 => self.replace_literal(&args),
            "preg_replace_callback" if args.len() == 3 => self.pattern(&args, true),
            "rawurlencode" | "urlencode" => {
                let input = strarg(0)?;
                let mut out = String::new();
                for b in input.bytes() {
                    if b == b' ' && name == "urlencode" {
                        out.push('+')
                    } else if b.is_ascii_alphanumeric()
                        || b"_.-".contains(&b)
                        || b == b'~' && name == "rawurlencode"
                    {
                        out.push(b as char)
                    } else {
                        out.push_str(&format!("%{b:02X}"))
                    }
                }
                text(&out)
            }
            "array_values" | "array_keys" => {
                let vals = values(get(0)?)?;
                self.list(
                    &vals
                        .into_iter()
                        .map(|(k, v)| if name == "array_keys" { k } else { v })
                        .collect::<Vec<_>>(),
                )
            }
            "headers_sent" if args.is_empty() => Ok(V::Bool(
                self.buffers
                    .first()
                    .map(|v| v.0)
                    .unwrap_or(self.output.len())
                    > 0,
            )),
            "header" => {
                let header = strarg(0)?;
                if header.contains(['\r', '\n', '\0'])
                    || self
                        .buffers
                        .first()
                        .map(|v| v.0)
                        .unwrap_or(self.output.len())
                        > 0
                {
                    return Err("invalid header or output sent".into());
                }
                if let Some(V::Int(code)) = args.get(2) {
                    if *code != 0 {
                        self.status = Some(*code)
                    }
                }
                if header.starts_with("HTTP/") {
                    self.status = header
                        .split_whitespace()
                        .nth(1)
                        .and_then(|x| x.parse().ok())
                }
                Ok(V::Null)
            }
            "http_response_code" => {
                let old = self.status;
                if !args.is_empty() {
                    self.status = Some(int(0)?);
                }
                Ok(old.map_or(V::Bool(!args.is_empty()), V::Int))
            }
            "extension_loaded" => Ok(V::Bool(matches!(
                strarg(0)?.to_ascii_lowercase().as_str(),
                "core" | "standard" | "spl" | "filter" | "pcre"
            ))),
            "printf" | "sprintf" => {
                let fmt = strarg(0)?;
                let mut pattern = fmt.chars();
                let mut result = String::new();
                let mut i = 1;
                while let Some(c) = pattern.next() {
                    if c != '%' {
                        result.push(c);
                        continue;
                    }
                    match pattern.next() {
                        Some('%') => {
                            result.push('%');
                            continue;
                        }
                        Some('s') => result.push_str(&strarg(i)?),
                        Some('d') => result.push_str(&int(i)?.to_string()),
                        _ => return Err("format specifier".into()),
                    }
                    if result.len() > OUTPUT_LIMIT {
                        return Err("format limit".into());
                    }
                    i += 1;
                }
                if name == "printf" {
                    crate::memory::reserve(&mut self.output, result.len(), OUTPUT_LIMIT)
                        .map_err(|_| "output limit")?;
                    self.output.extend(result.as_bytes());
                    return Ok(V::Int(result.len() as i64));
                }
                text(&result)
            }
            "array_replace_recursive" => {
                let V::Array(mut result) = get(0)?.share() else {
                    return Err("array expected".into());
                };
                for value in &args[1..] {
                    self.replace_nested(&mut result, value, 0)?
                }
                Ok(V::Array(result))
            }
            "str_split" => {
                let size = if args.len() == 1 { 1 } else { int(1)? };
                if size < 1 {
                    return Err("invalid chunk length".into());
                }
                let V::Bytes(input) = get(0)? else {
                    return Err("string expected".into());
                };
                let mut a = self.array();
                for part in input.as_bytes().chunks(size as usize) {
                    a.append(V::Bytes(
                        ByteString::from_bytes(part, OUTPUT_LIMIT).map_err(|_| "chunk")?,
                    ))
                    .map_err(|_| "chunks")?;
                }
                Ok(V::Array(a))
            }
            "array_merge_recursive" => self.merge_recursive(&args, 0),
            "array_merge" | "array_replace" => {
                let mut array = self.array();
                for value in &args {
                    for (k, v) in values(value)? {
                        if name == "array_merge" && matches!(k, V::Int(_)) {
                            array.append(v).map_err(|_| "merge limit")?;
                        } else {
                            array.set(key(&k)?, v).map_err(|_| "merge key")?;
                        }
                    }
                }
                Ok(V::Array(array))
            }
            "microtime" if args.first().is_some_and(|v| matches!(v, V::Bool(true))) => {
                Ok(V::Float(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_err(|_| "system time")?
                        .as_secs_f64(),
                ))
            }
            "rawurldecode" | "urldecode" => {
                let input = strarg(0)?;
                let data = input.as_bytes();
                let mut out = Vec::new();
                let mut i = 0;
                while i < data.len() {
                    if data[i] == b'%'
                        && data
                            .get(i + 1..i + 3)
                            .is_some_and(|v| v.iter().all(u8::is_ascii_hexdigit))
                    {
                        out.push(
                            u8::from_str_radix(&input[i + 1..i + 3], 16)
                                .map_err(|_| "url escape")?,
                        );
                        i += 3;
                    } else {
                        out.push(if data[i] == b'+' && name == "urldecode" {
                            b' '
                        } else {
                            data[i]
                        });
                        i += 1;
                    }
                }
                Ok(V::Bytes(
                    ByteString::from_bytes(&out, OUTPUT_LIMIT).map_err(|_| "URL limit")?,
                ))
            }
            "get_cfg_var" if args.len() == 1 => {
                let _ = strarg(0)?;
                Ok(V::Bool(false))
            }
            "preg_split"
                if (2..=4).contains(&args.len())
                    && matches!(args.get(2), None | Some(V::Int(-1 | 0)))
                    && matches!(args.get(3), None | Some(V::Int(0 | 2))) =>
            {
                if !pattern::excludes(&strarg(0)?, &strarg(1)?) {
                    let pieces = pattern::groups::search(
                        &strarg(0)?,
                        &strarg(1)?,
                        &mut self.work,
                        Some(matches!(args.get(3), Some(V::Int(2)))),
                        None,
                        &mut 0,
                        &mut Map::new(),
                    )?;
                    return self.list(&pieces);
                }
                self.list(&args[1..2])
            }
            "class_implements" => {
                let class = self.object_class(get(0)?)?;
                let mut queue = vec![class];
                let mut seen = HashSet::new();
                let mut result = self.array();
                while let Some(id) = queue.pop() {
                    let id = id.to_ascii_lowercase();
                    if !seen.insert(id.clone()) {
                        continue;
                    }
                    if let Some(c) = self.classes.get(&id) {
                        if !c.base.is_empty() {
                            queue.push(c.base.clone());
                        }
                        for n in &c.interfaces {
                            result
                                .set(Key::bytes(n.as_bytes()), text(n)?)
                                .map_err(|_| "interfaces")?;
                            queue.push(n.clone());
                        }
                    }
                }
                Ok(V::Array(result))
            }
            "mb_internal_encoding" if args.is_empty() => text("UTF-8"),
            "mb_internal_encoding"
                if args.len() == 1 && strarg(0)?.eq_ignore_ascii_case("UTF-8") =>
            {
                Ok(V::Bool(true))
            }
            "parse_url" if args.len() == 2 => {
                let v = self.uri(&strarg(0)?, false)?;
                if int(1)? == -1 {
                    return Ok(v);
                }
                let V::Array(url) = v else { return Ok(v) };
                let k = [
                    "scheme", "host", "port", "user", "pass", "path", "query", "fragment",
                ]
                .get(int(1)? as usize)
                .ok_or("url component")?;
                Ok(url.get(&Key::bytes(k.as_bytes())).map_or(V::Null, V::share))
            }
            "parse_url" if args.len() == 1 => self.uri(&strarg(0)?, false),
            "pathinfo" if int(1)? == 4 => {
                let path = strarg(0)?;
                let filename = path.trim_end_matches('/').rsplit('/').next().unwrap_or("");
                text(filename.rsplit_once('.').map_or("", |p| p.1))
            }
            "filter_var" if int(1)? == 516 && (args.len() == 2 || int(2)? == 0) => {
                if matches!(get(0)?, V::Array(_) | V::Object(_)) {
                    Ok(V::Bool(false))
                } else {
                    text(&strarg(0)?)
                }
            }
            "filter_var" if matches!(int(1)?, 257..=259) && args.len() == 3 => {
                let flags = match get(2)? {
                    V::Array(a) if a.len() == 1 => {
                        a.get(&Key::bytes(b"flags")).ok_or("filter options")?
                    }
                    v => v,
                };
                let V::Int(flags) = flags else {
                    return Err("filter flags".into());
                };
                if flags & !(33554432 | 134217728) != 0 {
                    return Err("unsupported filter flags".into());
                }
                let null = flags & 134217728 != 0;
                if matches!(get(0)?, V::Array(_) | V::Object(_)) {
                    return Ok(if null { V::Null } else { V::Bool(false) });
                }
                let result = self.named(f, name, vec![get(0)?.share(), get(1)?.share()])?;
                if null
                    && matches!(result, V::Bool(false))
                    && (int(1)? != 258
                        || !matches!(
                            strarg(0)?.trim().to_ascii_lowercase().as_str(),
                            "0" | "false" | "off" | "no" | ""
                        ))
                {
                    Ok(V::Null)
                } else {
                    Ok(result)
                }
            }
            "filter_var" if int(1)? == 257 && args.len() == 2 => {
                let raw = strarg(0)?;
                let raw = raw.trim();
                let digits = raw.trim_start_matches(['+', '-']);
                if digits.len() > 1 && digits.starts_with('0') {
                    return Ok(V::Bool(false));
                }
                Ok(raw.parse::<i64>().map_or(V::Bool(false), V::Int))
            }
            "filter_var" if int(1)? == 259 && args.len() == 2 => Ok(strarg(0)?
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .map_or(V::Bool(false), V::Float)),
            "filter_var"
                if int(1)? == 258
                    && (args.len() == 2
                        || (args.len() == 3 && matches!(int(2)?, 0 | 134217728))) =>
            {
                Ok(match strarg(0)?.trim().to_ascii_lowercase().as_str() {
                    "1" | "true" | "on" | "yes" => V::Bool(true),
                    "0" | "false" | "off" | "no" | "" => V::Bool(false),
                    _ if args.len() == 3 && int(2)? == 134217728 => V::Null,
                    _ => V::Bool(false),
                })
            }
            "array_key_last" | "array_key_first" => {
                let V::Array(a) = get(0)? else {
                    return Err("array key".into());
                };
                if a.len() == 0 {
                    return Ok(V::Null);
                }
                let (k, _) = a
                    .entry(if name == "array_key_last" {
                        a.len() - 1
                    } else {
                        0
                    })
                    .ok_or("array key position")?;
                if let Some(n) = k.as_int() {
                    Ok(V::Int(n))
                } else {
                    Ok(V::Bytes(
                        ByteString::from_bytes(k.as_bytes().ok_or("key")?, OUTPUT_LIMIT)
                            .map_err(|_| "key bytes")?,
                    ))
                }
            }
            "filter_var" if int(1)? == 273 && args.len() == 2 => self.uri(&strarg(0)?, true),
            "filter_var" if int(1)? == 275 => {
                let addr = strarg(0)?;
                let valid = match args.get(2) {
                    None => addr.parse::<std::net::IpAddr>().is_ok(),
                    Some(V::Int(2097152)) => addr.parse::<std::net::Ipv6Addr>().is_ok(),
                    _ => return Err("IP filter flags".into()),
                };
                if valid {
                    text(&addr)
                } else {
                    Ok(V::Bool(false))
                }
            }
            "strstr" => {
                let input = strarg(0)?;
                let needle = strarg(1)?;
                match input.find(&needle) {
                    Some(i) if args.len() > 2 && yes(get(2)?)? => text(&input[..i]),
                    Some(i) => text(&input[i..]),
                    None => Ok(V::Bool(false)),
                }
            }
            "strpbrk" => {
                let input = strarg(0)?;
                let mask = strarg(1)?;
                match input.find(|c: char| mask.contains(c)) {
                    Some(i) => text(&input[i..]),
                    None => Ok(V::Bool(false)),
                }
            }
            "number_format" if (1..=4).contains(&args.len()) => {
                let n = strarg(0)?
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| "expected number")?;
                let places = if args.len() > 1 { int(1)? } else { 0 };
                if !(-14..=14).contains(&places) || !n.is_finite() {
                    return Err("number_format range".into());
                }
                let sep = |i, default: &str| match args.get(i) {
                    Some(V::Null) | None => Ok(default.to_owned()),
                    _ => strarg(i),
                };
                let decimal = sep(2, ".")?;
                let group = sep(3, ",")?;
                let scale = 10f64.powi(places as i32);
                let scaled = n.abs() * scale;
                if scaled > 9e15 {
                    return Err("number_format precision".into());
                }
                let units = scaled.round() as u64;
                let places = places as i32;
                let digits = if places < 0 {
                    (units as u128 * 10u128.pow((-places) as u32)).to_string()
                } else {
                    format!("{:0width$}", units, width = places as usize + 1)
                };
                let (whole, frac) = digits.split_at(digits.len() - places.max(0) as usize);
                if digits.len() + decimal.len() + group.len() * ((whole.len() - 1) / 3) + 1
                    > OUTPUT_LIMIT
                {
                    return Err("number_format output limit".into());
                }
                let mut out = String::new();
                if n < 0.0 && units > 0 {
                    out.push('-')
                }
                for (i, c) in whole.chars().enumerate() {
                    if i != 0 && (whole.len() - i) % 3 == 0 {
                        out.push_str(&group)
                    }
                    out.push(c);
                }
                if !frac.is_empty() {
                    out.push_str(&decimal);
                    out.push_str(frac)
                }
                text(&out)
            }
            "array_is_list" if args.len() == 1 => Ok(V::Bool(
                values(get(0)?)?
                    .iter()
                    .enumerate()
                    .all(|(i, (k, _))| matches!(k,V::Int(n) if *n==i as i64)),
            )),
            "md5" if (1..=2).contains(&args.len()) => {
                let bytes = match get(0)? {
                    V::Bytes(v) => v.share(),
                    v => bytes(&string(v)?)?,
                };
                self.work = self
                    .work
                    .checked_sub(bytes.len() / 32)
                    .ok_or("digest work limit")?;
                let digest = digest::md5(bytes.as_bytes());
                if args.len() == 2 && yes(get(1)?)? {
                    Ok(V::Bytes(
                        ByteString::from_bytes(&digest, 16).map_err(|_| "digest size")?,
                    ))
                } else {
                    Self::hex(&digest)
                }
            }
            "bin2hex" if args.len() == 1 => {
                let V::Bytes(bytes) = get(0)? else {
                    return Err("expected byte string".into());
                };
                Self::hex(bytes.as_bytes())
            }
            "assert" if (1..=2).contains(&args.len()) => {
                if yes(get(0)?)? {
                    Ok(V::Bool(true))
                } else {
                    Err("assertion failed".into())
                }
            }
            "strip_tags" if args.len() == 1 => {
                let raw = strarg(0)?;
                let mut out = String::new();
                let mut chars = raw.chars().peekable();
                let mut depth = 0usize;
                let mut quote = None;
                while let Some(ch) = chars.next() {
                    if ch == '\0' {
                        continue;
                    }
                    if let Some(q) = quote {
                        if ch == q {
                            quote = None
                        }
                        continue;
                    }
                    if ch == '<' && !chars.peek().is_some_and(|x| x.is_ascii_whitespace()) {
                        depth += 1;
                        continue;
                    }
                    if depth == 0 {
                        out.push(ch)
                    } else if ch == '>' {
                        depth -= 1
                    } else if matches!(ch, '\'' | '"') {
                        quote = Some(ch)
                    }
                }
                text(&out)
            }
            "htmlspecialchars" if (1..=3).contains(&args.len()) => {
                let flags = if args.len() > 1 { int(1)? } else { 11 };
                if flags & !11 != 0
                    || (args.len() > 2
                        && !matches!(get(2)?, V::Null)
                        && !strarg(2)?.eq_ignore_ascii_case("UTF-8"))
                {
                    return Err("HTML encoding".into());
                }
                let mut out = String::new();
                for ch in strarg(0)?.chars() {
                    match ch {
                        '&' => out.push_str("&amp;"),
                        '<' => out.push_str("&lt;"),
                        '>' => out.push_str("&gt;"),
                        '"' if flags & 2 != 0 => out.push_str("&quot;"),
                        '\'' if flags & 1 != 0 => out.push_str("&#039;"),
                        _ => out.push(ch),
                    }
                    if out.len() > OUTPUT_LIMIT {
                        return Err("HTML size".into());
                    }
                }
                text(&out)
            }
            "ucfirst" | "lcfirst" if args.len() == 1 => {
                let mut v = strarg(0)?;
                if let Some(first) = v.get_mut(..1) {
                    if name == "ucfirst" {
                        first.make_ascii_uppercase()
                    } else {
                        first.make_ascii_lowercase()
                    }
                }
                text(&v)
            }
            // Each CLI request has its own process. Report its resident peak in
            // bytes on Linux. There is no Zend allocator in this engine.
            "memory_get_peak_usage"
                if args.is_empty() || matches!(args.as_slice(), [V::Bool(false)]) =>
            {
                let info = std::fs::read_to_string("/proc/self/status")
                    .map_err(|_| "peak memory unavailable")?;
                let peak = info
                    .lines()
                    .find_map(|s| s.strip_prefix("VmHWM:"))
                    .and_then(|s| s.trim().strip_suffix(" kB"))
                    .and_then(|s| s.parse::<i64>().ok())
                    .and_then(|n| n.checked_mul(1024))
                    .ok_or("peak memory unavailable")?;
                Ok(V::Int(peak))
            }
            "is_numeric" => Ok(V::Bool(match get(0)? {
                V::Int(_) | V::Float(_) => true,
                V::Bytes(_) => strarg(0)?.trim().parse::<f64>().is_ok_and(f64::is_finite),
                _ => false,
            })),
            "register_shutdown_function" => {
                if self.shutdown.len() >= 32 || !self.callable(get(0)?) {
                    return Err("shutdown callback".into());
                }
                self.shutdown
                    .push((get(0)?.share(), args[1..].iter().map(V::share).collect()));
                Ok(V::Null)
            }
            "error_get_last" if args.is_empty() => Ok(V::Null),
            "date_default_timezone_set" => {
                let zone = strarg(0)?;
                if !matches!(zone.as_str(), "UTC" | "Etc/UTC" | "GMT") {
                    return Err("unsupported timezone".into());
                }
                self.timezone = zone;
                Ok(V::Bool(true))
            }
            "date_default_timezone_get" => text(&self.timezone),
            "set_error_handler" | "set_exception_handler" => {
                let cb = get(0)?;
                if !matches!(cb, V::Null) && !self.callable(cb) {
                    return Err("invalid handler".into());
                }
                let stack = self.handlers.entry(name[4..].into()).or_default();
                if stack.len() > 32 {
                    return Err("handler limit".into());
                }
                let previous = stack.last().map_or(V::Null, V::share);
                stack.push(cb.share());
                Ok(previous)
            }
            "restore_error_handler" | "restore_exception_handler" => {
                self.handlers.entry(name[8..].into()).or_default().pop();
                Ok(V::Bool(true))
            }
            "get_resource_type" | "stream_isatty" => {
                use std::io::IsTerminal;
                let V::Object(o) = get(0)? else {
                    return Err("not a stream".into());
                };
                let (_, _, uri) = self.streams.get(o).ok_or("missing stream")?;
                if name == "get_resource_type" {
                    return text("stream");
                }
                Ok(V::Bool(match uri.as_str() {
                    "php://stdout" => std::io::stdout().is_terminal(),
                    "php://stderr" => std::io::stderr().is_terminal(),
                    _ => false,
                }))
            }
            "fopen" => {
                if self.streams.len() >= 32 {
                    return Err("stream limit".into());
                }
                if !(matches!(strarg(0)?.as_str(), "php://stdout" | "php://stderr")
                    && matches!(strarg(1)?.as_str(), "wb" | "w"))
                    && (!matches!(strarg(0)?.as_str(), "php://temp" | "php://memory")
                        || !matches!(strarg(1)?.as_str(), "rw+" | "wb+" | "w+" | "r+" | "w+b"))
                {
                    return Err("only request-local temporary streams".into());
                }
                let id = self.heap.object().map_err(|_| "stream limit")?;
                self.streams
                    .insert(id, (std::io::Cursor::new(Vec::new()), false, strarg(0)?));
                Ok(V::Object(id))
            }
            "is_resource" => Ok(V::Bool(
                matches!(get(0)?,V::Object(id) if self.streams.contains_key(id)),
            )),
            "feof"
            | "fstat"
            | "rewind"
            | "ftell"
            | "fwrite"
            | "fread"
            | "stream_get_contents"
            | "stream_get_meta_data" => {
                use std::io::{Seek, Write};
                let V::Object(o) = get(0)? else {
                    return Err("not a stream".into());
                };
                let mut a = self.array();
                let (file, eof, uri) = self.streams.get_mut(o).ok_or("missing stream")?;
                let output = matches!(uri.as_str(), "php://stdout" | "php://stderr");
                if output && !matches!(name, "stream_get_meta_data" | "fwrite") {
                    return Err("unsupported output stream operation".into());
                }
                match name {
                    "feof" => Ok(V::Bool(*eof)),
                    "rewind" => {
                        *eof = false;
                        Ok(V::Bool(file.rewind().is_ok()))
                    }
                    "fstat" => {
                        let names = [
                            "dev", "ino", "mode", "nlink", "uid", "gid", "rdev", "size", "atime",
                            "mtime", "ctime", "blksize", "blocks",
                        ];
                        let values = [
                            12,
                            0,
                            0o100666,
                            1,
                            0,
                            0,
                            -1,
                            file.get_ref().len() as i64,
                            0,
                            0,
                            0,
                            -1,
                            -1,
                        ];
                        for n in values {
                            a.append(V::Int(n)).map_err(|_| "stat")?;
                        }
                        for (k, n) in names.into_iter().zip(values) {
                            a.set(Key::bytes(k.as_bytes()), V::Int(n))
                                .map_err(|_| "stat")?;
                        }
                        Ok(V::Array(a))
                    }
                    "ftell" => Ok(V::Int(file.position() as i64)),
                    "fwrite" => {
                        let V::Bytes(data) = get(1)? else {
                            return Err("stream data".into());
                        };
                        if file.position() as usize + data.len() > OUTPUT_LIMIT {
                            return Err("stream size".into());
                        }
                        if output {
                            if uri == "php://stderr" {
                                return Err("stderr write unsupported".into());
                            }
                            crate::memory::reserve(&mut self.output, data.len(), OUTPUT_LIMIT)
                                .map_err(|_| "output limit")?;
                            self.output.extend(data.as_bytes());
                            return Ok(V::Int(data.len() as i64));
                        }
                        file.write_all(data.as_bytes()).map_err(|_| "write")?;
                        Ok(V::Int(data.len() as i64))
                    }
                    "stream_get_meta_data" => {
                        for (k, v) in [
                            ("wrapper_type", text("PHP")?),
                            (
                                "stream_type",
                                text(if output {
                                    "STDIO"
                                } else if uri == "php://temp" {
                                    "TEMP"
                                } else {
                                    "MEMORY"
                                })?,
                            ),
                            ("mode", text(if output { "wb" } else { "w+b" })?),
                            ("unread_bytes", V::Int(0)),
                            ("seekable", V::Bool(!output)),
                            ("uri", text(uri)?),
                        ] {
                            a.set(Key::bytes(k.as_bytes()), v).map_err(|_| "metadata")?;
                        }
                        Ok(V::Array(a))
                    }
                    _ => {
                        let mut buf = vec![];
                        let n = if args.len() > 1 { int(1)? } else { -1 };
                        file.take((n as u64).min(OUTPUT_LIMIT as u64))
                            .read_to_end(&mut buf)
                            .map_err(|_| "read")?;
                        *eof = n < 0 || buf.len() < n as usize;
                        Ok(V::Bytes(
                            ByteString::from_bytes(&buf, OUTPUT_LIMIT)
                                .map_err(|_| "stream bytes")?,
                        ))
                    }
                }
            }
            "get_called_class" => text(&f.ctx.called),
            "get_class" => text(&self.object_class(get(0)?)?),
            "func_get_args" => self.list(&f.args),
            "func_num_args" => Ok(V::Int(f.args.len() as i64)),
            "get_included_files" | "get_required_files" => self.list(
                &self
                    .files
                    .iter()
                    .map(|p| text(p.to_str().ok_or("path")?))
                    .collect::<R<Vec<_>>>()?,
            ),
            "is_writable" | "is_writeable" => {
                Ok(V::Bool(self.path(f, &strarg(0)?).is_ok_and(|p| {
                    p.metadata().is_ok_and(|m| !m.permissions().readonly())
                })))
            }
            "file_exists" | "is_file" | "is_dir" => Ok(V::Bool(
                self.path(f, &strarg(0)?).is_ok_and(|p| match name {
                    "is_file" => p.is_file(),
                    "is_dir" => p.is_dir(),
                    _ => true,
                }),
            )),
            "error_reporting" if args.len() <= 1 => {
                let prev = self.settings.error_reporting;
                if !args.is_empty() {
                    self.settings.error_reporting = int(0)? as i32;
                }
                Ok(V::Int(i64::from(prev)))
            }
            "ini_parse_quantity" => {
                let raw = strarg(0)?;
                let raw = raw.trim();
                let shift = match raw.as_bytes().last().map(|b| b.to_ascii_lowercase()) {
                    Some(b'k') => 10,
                    Some(b'm') => 20,
                    Some(b'g') => 30,
                    _ => 0,
                };
                let num = if shift == 0 {
                    raw
                } else {
                    raw[..raw.len() - 1].trim_end()
                };
                let n = num.parse::<i64>().map_err(|_| "quantity")?;
                Ok(V::Int(
                    n.checked_mul(1 << shift).ok_or("quantity overflow")?,
                ))
            }
            // The CLI has no HTTP entity body. php://stdin is a separate stream.
            "file_get_contents" if args.len() == 1 && strarg(0)? == "php://input" => text(""),
            "file_get_contents" if args.len() == 1 => {
                let path = match self.path(f, &strarg(0)?) {
                    Err(e) if f.suppression > 0 && e == "module not found" => {
                        return Ok(V::Bool(false))
                    }
                    result => result?,
                };
                if !matches!(
                    path.extension().and_then(|v| v.to_str()),
                    Some("php" | "inc" | "phtml")
                ) || !path.is_file()
                {
                    return Err("unsupported local file type".into());
                }
                let data = self.read_unit(&path)?;
                Ok(V::Bytes(
                    ByteString::from_bytes(&data, SOURCE_LIMIT).map_err(|_| "file size")?,
                ))
            }
            "token_get_all" if args.len() == 1 => self.tokenize(&strarg(0)?),
            "ini_set" | "ini_get" => {
                let option = strarg(0)?;
                let old = match option.as_str() {
                    "zlib.output_compression" if name == "ini_get" => return Ok(V::Bool(false)),
                    "post_max_size" => "8M".into(),
                    "upload_max_filesize" => "2M".into(),
                    "max_file_uploads" => "20".into(),
                    "request_order" => String::new(),
                    "variables_order" => "EGPCS".into(),
                    "default_charset" => "UTF-8".into(),
                    "arg_separator.input" => "&".into(),
                    "display_errors" => {
                        if self.settings.display_errors {
                            "1".to_string()
                        } else {
                            "0".to_string()
                        }
                    }
                    "error_reporting" => self.settings.error_reporting.to_string(),
                    _ if name == "ini_get" => return Ok(V::Bool(false)),
                    _ => return Err(format!("unknown directive {option}")),
                };
                if name == "ini_set" {
                    self.settings.apply(&format!("{option}={}", strarg(1)?))?
                }
                text(&old)
            }
            "realpath" => match self.path(f, &strarg(0)?) {
                Ok(p) => text(p.to_str().ok_or("path")?),
                Err(_) => Ok(V::Bool(false)),
            },
            "define" if args.len() == 2 || (args.len() == 3 && !yes(get(2)?)?) => {
                let name = self
                    .constants
                    .argument_name(get(0)?, DEFAULT_LIMITS)
                    .map_err(|_| "constant name")?;
                if !self
                    .constants
                    .insert(&name, get(1)?, DEFAULT_LIMITS)
                    .map_err(|_| "constant value")?
                {
                    return Err("constant already defined".into());
                }
                Ok(V::Bool(true))
            }
            "constant" if self.declared.contains_key(&strarg(0)?) => {
                Ok(lookup(&self.declared, &strarg(0)?))
            }
            "defined" if self.declared.contains_key(&strarg(0)?) => Ok(V::Bool(true)),
            "constant" => self
                .constants
                .lookup(strarg(0)?.as_bytes(), DEFAULT_LIMITS)
                .map_err(|_| "constant lookup")?
                .ok_or("undefined constant".into()),
            "defined" if strarg(0)?.contains("::") => {
                let id = strarg(0)?;
                let (class, key) = id.split_once("::").ok_or("class constant")?;
                self.autoload(class)?;
                let mut owner = class.to_ascii_lowercase();
                while let Some(c) = self.classes.get(&owner) {
                    if c.kind == "trait" {
                        break;
                    }
                    if c.constants.contains_key(key) {
                        return Ok(V::Bool(true));
                    }
                    owner = c.base.to_ascii_lowercase();
                }
                Ok(V::Bool(false))
            }
            "defined" => Ok(V::Bool(
                self.constants
                    .contains(strarg(0)?.as_bytes(), DEFAULT_LIMITS)
                    .map_err(|_| "constant name")?,
            )),
            "glob" if matches!(args.get(1), None | Some(V::Int(0 | 8192))) => {
                let path = strarg(0)?;
                if path.contains(['*', '?', '[', '\\']) {
                    return Err("glob wildcard unsupported".into());
                }
                match self.path(f, &path) {
                    Ok(p) if p.is_dir() || !matches!(args.get(1), Some(V::Int(8192))) => {
                        self.list(&args[..1])
                    }
                    Ok(_) => self.list(&[]),
                    Err(e) if e == "module not found" => self.list(&[]),
                    Err(e) => Err(e),
                }
            }
            "dirname" => {
                let mut p = PathBuf::from(strarg(0)?);
                let levels = if args.len() > 1 { int(1)? } else { 1 };
                if !(1..=128).contains(&levels) {
                    return Err("path levels".into());
                }
                for _ in 0..levels {
                    p.pop();
                }
                text(p.to_str().ok_or("path")?)
            }
            "getenv" if args.len() == 1 => {
                let key = strarg(0)?;
                if key.is_empty() || key.contains(['=', '\0']) {
                    return Ok(V::Bool(false));
                }
                match std::env::var(&key) {
                    Ok(v) => text(&v),
                    Err(std::env::VarError::NotPresent) => Ok(V::Bool(false)),
                    _ => Err("non UTF-8 environment".into()),
                }
            }
            "get_object_vars" => {
                let V::Object(id) = get(0)? else {
                    return Err("expected object".into());
                };
                let mut a = self.array();
                for (k, v) in self
                    .heap
                    .comparison_fields(*id)
                    .map_err(|_| "object fields")?
                    .1
                {
                    let field = std::str::from_utf8(k.as_bytes()).map_err(|_| "field encoding")?;
                    if !matches!(v, V::Undefined) && self.visible(*id, field, f) {
                        a.set(Key::bytes(k.as_bytes()), v.share())
                            .map_err(|_| "property count")?;
                    }
                }
                Ok(V::Array(a))
            }
            "array_map" if args.len() > 2 => {
                let lists = args[1..].iter().map(values).collect::<R<Vec<_>>>()?;
                let size = lists.iter().map(Vec::len).max().unwrap_or(0);
                let mut out = self.array();
                self.work = self
                    .work
                    .checked_sub(size.saturating_mul(lists.len()))
                    .ok_or("map budget")?;
                for i in 0..size {
                    let row: Vec<_> = lists
                        .iter()
                        .map(|v| v.get(i).map_or(V::Null, |p| p.1.share()))
                        .collect();
                    let v = if matches!(get(0)?, V::Null) {
                        self.list(&row)?
                    } else {
                        self.invoke(get(0)?, row)?
                    };
                    out.append(v).map_err(|_| "array map")?;
                }
                Ok(V::Array(out))
            }
            "array_diff_key" | "array_intersect_key" if args.len() > 1 => {
                let mut result = self.array();
                for (k, v) in values(get(0)?)? {
                    let key = key(&k)?;
                    let mut keep = true;
                    for other in &args[1..] {
                        let V::Array(other) = other else {
                            return Err("expected array".into());
                        };
                        if other.get(&key).is_some() != (name == "array_intersect_key") {
                            keep = false;
                            break;
                        }
                    }
                    if keep {
                        result.set(key, v).map_err(|_| "array result")?;
                    }
                }
                Ok(V::Array(result))
            }
            "array_combine" => {
                let keys = values(get(0)?)?;
                let vals = values(get(1)?)?;
                if keys.len() != vals.len() {
                    return Err("array sizes".into());
                }
                let mut out = self.array();
                for ((_, k), (_, v)) in keys.into_iter().zip(vals) {
                    out.set(key(&k)?, v).map_err(|_| "combine limit")?;
                }
                Ok(V::Array(out))
            }
            "array_filter" | "array_map"
                if args.len() == 2 || (name == "array_filter" && args.len() == 1) =>
            {
                let map = name == "array_map";
                let mut out = self.array();
                for (k, v) in values(get(usize::from(map))?)? {
                    let result = match args.get(usize::from(!map)) {
                        None | Some(V::Null) => v.share(),
                        Some(cb) => self.invoke(cb, vec![v.share()])?,
                    };
                    if map || yes(&result)? {
                        out.set(key(&k)?, if map { result } else { v })
                            .map_err(|_| "array result")?;
                    }
                }
                Ok(V::Array(out))
            }
            "array_unique" if args.len() == 1 => {
                let mut seen = HashSet::new();
                let mut out = self.array();
                for (k, v) in values(get(0)?)? {
                    if seen.insert(string(&v)?) {
                        out.set(key(&k)?, v).map_err(|_| "array_unique")?;
                    }
                }
                Ok(V::Array(out))
            }
            "in_array" => Ok(V::Bool(
                values(get(1)?)?.iter().any(|(_, v)| same(v, &args[0])),
            )),
            "key_exists" | "array_key_exists" => {
                let V::Array(a) = get(1)? else {
                    return Err("not array".into());
                };
                Ok(V::Bool(a.get(&key(get(0)?)?).is_some()))
            }
            "count"
                if matches!(get(0)?, V::Object(_))
                    && self.is_a(&self.object_class(get(0)?)?, "Countable") =>
            {
                self.dispatch(f, get(0)?, "count", vec![])
            }
            "count" => Ok(V::Int(values(get(0)?)?.len() as i64)),
            "strlen" => Ok(V::Int(strarg(0)?.len() as i64)),
            "strtolower" => text(&strarg(0)?.to_ascii_lowercase()),
            "ucwords" => {
                let str = strarg(0)?;
                let delim = if args.len() == 1 {
                    " \t\r\n\x0c\x0b".into()
                } else {
                    strarg(1)?
                };
                let mut start = true;
                text(
                    &str.chars()
                        .map(|c| {
                            let ch = if start { c.to_ascii_uppercase() } else { c };
                            start = delim.contains(c);
                            ch
                        })
                        .collect::<String>(),
                )
            }
            "strtoupper" => text(&strarg(0)?.to_ascii_uppercase()),
            "str_starts_with" => Ok(V::Bool(strarg(0)?.starts_with(&strarg(1)?))),
            "str_ends_with" => Ok(V::Bool(strarg(0)?.ends_with(&strarg(1)?))),
            "str_contains" => Ok(V::Bool(strarg(0)?.contains(&strarg(1)?))),
            "mb_strlen" | "mb_strpos" | "mb_substr" => {
                let src = strarg(0)?;
                let option = if name == "mb_strlen" { 1 } else { 3 };
                if args.len() > option
                    && !matches!(get(option)?, V::Null)
                    && !strarg(option)?.eq_ignore_ascii_case("utf-8")
                {
                    return Err("only UTF-8 multibyte operations".into());
                }
                let len = src.chars().count() as i64;
                if name == "mb_strlen" {
                    return Ok(V::Int(len));
                }
                let start = if name == "mb_substr" {
                    int(1)?
                } else if args.len() >= 3 {
                    int(2)?
                } else {
                    0
                };
                let start = if start < 0 { len + start } else { start };
                if name == "mb_strpos" && !(0..=len).contains(&start) {
                    return Err("mb_strpos offset".into());
                }
                let start = start.clamp(0, len);
                let tail = &src[src
                    .char_indices()
                    .nth(start as usize)
                    .map_or(src.len(), |x| x.0)..];
                if name == "mb_strpos" {
                    return Ok(tail.find(&strarg(1)?).map_or(V::Bool(false), |pos| {
                        V::Int(start + tail[..pos].chars().count() as i64)
                    }));
                }
                let count = if args.len() < 3 || matches!(get(2)?, V::Null) {
                    len
                } else {
                    int(2)?
                };
                let count = if count < 0 {
                    (len + count - start).max(0)
                } else {
                    count
                };
                text(&tail.chars().take(count as usize).collect::<String>())
            }
            "strrpos" | "strpos" => {
                let a = strarg(0)?;
                let b = strarg(1)?;
                let offset = if args.len() > 2 { int(2)? } else { 0 };
                let n = if offset < 0 {
                    a.len() as i64 + offset
                } else {
                    offset
                } as usize;
                let tail = a.get(n..).ok_or("string search offset")?;
                let pos = if name == "strpos" {
                    tail.find(&b).map(|i| n + i)
                } else if offset < 0 {
                    a.get(..(n + b.len()).min(a.len()))
                        .ok_or("boundary")?
                        .rfind(&b)
                } else {
                    tail.rfind(&b).map(|i| n + i)
                };
                Ok(pos.map_or(V::Bool(false), |n| V::Int(n as i64)))
            }
            "substr" => {
                let a = strarg(0)?;
                let n = a.len() as i64;
                let offset = int(1)?;
                let start = if offset < 0 {
                    (n + offset).max(0)
                } else {
                    offset.min(n)
                };
                let end = if args.len() < 3 {
                    n
                } else {
                    let len = int(2)?;
                    if len < 0 {
                        (n + len).max(start)
                    } else {
                        start.saturating_add(len).min(n)
                    }
                };
                text(a.get(start as usize..end as usize).ok_or("string slice")?)
            }
            "strtr" => {
                let mut buf = strarg(0)?.into_bytes();
                let from = strarg(1)?;
                let to = strarg(2)?;
                for b in &mut buf {
                    if let Some(x) = from
                        .as_bytes()
                        .iter()
                        .position(|v| v == b)
                        .and_then(|i| to.as_bytes().get(i))
                    {
                        *b = *x
                    }
                }
                text(std::str::from_utf8(&buf).map_err(|_| "encoding")?)
            }
            "str_replace" | "str_ireplace" if args.len() == 3 => {
                let needles = if let V::Array(_) = get(0)? {
                    values(get(0)?)?
                        .iter()
                        .map(|(_, v)| string(v))
                        .collect::<R<Vec<_>>>()?
                } else {
                    vec![strarg(0)?]
                };
                let mut out = strarg(2)?;
                let replacements = if matches!(get(1)?, V::Array(_)) {
                    Some(values(get(1)?)?)
                } else {
                    None
                };
                for (index, n) in needles.into_iter().enumerate() {
                    let replacement = match &replacements {
                        Some(items) => items
                            .get(index)
                            .map(|p| string(&p.1))
                            .transpose()?
                            .unwrap_or_default(),
                        None => strarg(1)?,
                    };
                    if n.is_empty() {
                        continue;
                    }
                    if name == "str_ireplace" {
                        let mut next = String::new();
                        let mut offset = 0;
                        for (pos, _) in out
                            .to_ascii_lowercase()
                            .match_indices(&n.to_ascii_lowercase())
                        {
                            if next.len() + pos - offset + replacement.len() > OUTPUT_LIMIT {
                                return Err("replacement size".into());
                            }
                            next.push_str(&out[offset..pos]);
                            next.push_str(&replacement);
                            offset = pos + n.len();
                        }
                        next.push_str(&out[offset..]);
                        if next.len() > OUTPUT_LIMIT {
                            return Err("replacement size".into());
                        }
                        out = next;
                        continue;
                    }
                    if out.matches(&n).count().saturating_mul(replacement.len()) > OUTPUT_LIMIT {
                        return Err("replacement limit".into());
                    }
                    out = out.replace(&n, &replacement);
                    if out.len() > OUTPUT_LIMIT {
                        return Err("replacement size".into());
                    }
                }
                text(&out)
            }
            _ => {
                let op = super::super::Sequence::named(lower.as_bytes())
                    .ok_or_else(|| format!("unknown function {name}"))?;
                if !op.accepts(args.len()) || op.mutates() {
                    return Err(format!("invalid arguments {name}"));
                }
                super::super::sequence::apply(
                    op,
                    &args,
                    self.mode,
                    OUTPUT_LIMIT,
                    &mut self.work,
                    &self.heap,
                )
                .map(|r| r.0)
                .map_err(|e| format!("{name} {e:?}"))
            }
        }
    }
}
fn same(a: &V, b: &V) -> bool {
    if let (V::Array(a), V::Array(b)) = (a, b) {
        if a.len() != b.len() {
            return false;
        }
        return (0..a.len()).all(|i| {
            a.entry(i)
                .is_some_and(|(k, v)| b.get(&k).is_some_and(|w| same(v, w)))
        });
    }
    matches!(
        super::super::binary(Op::StrictEq, a, b, OUTPUT_LIMIT),
        Ok(V::Bool(true))
    )
}
