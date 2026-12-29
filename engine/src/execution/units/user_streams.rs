//! Request-local PHP wrappers. Virtual includes execute bytes supplied by
//! their PHP callbacks through the same parser and budgets as local includes.
use super::*;

const RESERVED: &[&str] = &["file", "php", "data", "http", "https", "ftp", "ftps", "glob", "phar", "zlib"];
const MAX_URI: usize = 4096;

fn protocol(name: &str) -> Option<String> {
    let mut bytes = name.bytes();
    if !bytes.next().is_some_and(|byte| byte.is_ascii_alphabetic())
        || name.len() > 64 || !bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.'))
    {
        return None;
    }
    Some(name.to_ascii_lowercase())
}

fn uri_protocol(uri: &str) -> Option<String> {
    protocol(uri.split_once("://")?.0)
}

fn include_entries(paths: &str) -> impl Iterator<Item = &str> {
    let mut remaining = paths;
    std::iter::from_fn(move || {
        if remaining.is_empty() { return None; }
        let delimiter = remaining.match_indices(':')
            .find(|(index, _)| !remaining[*index + 1..].starts_with("//"))
            .map(|(index, _)| index);
        let result = if let Some(delimiter) = delimiter {
            let path = &remaining[..delimiter];
            remaining = &remaining[delimiter + 1..];
            path
        } else {
            std::mem::take(&mut remaining)
        };
        Some(result)
    })
}

impl Request {
    pub(super) fn wrapper_builtin(&mut self, frame: &Frame, name: &str, args: &[V], line: Option<u32>) -> R<V> {
        match name {
            "get_include_path" => text(&self.include_path),
            "set_include_path" => {
                let value = args.first().ok_or("include path argument")?;
                let next = string(value)?;
                if next.is_empty() || next.len() > MAX_URI || next.contains('\0') {
                    return Ok(V::Bool(false));
                }
                let previous = text(&self.include_path)?;
                self.include_path = next;
                Ok(previous)
            }
            "stream_get_wrappers" => {
                let mut names = vec![text("php")?, text("file")?, text("data")?];
                let mut wrappers: Vec<_> = self.user_wrappers.keys().collect();
                wrappers.sort_unstable();
                for name in wrappers { names.push(text(name)?); }
                self.list(&names)
            }
            "stream_wrapper_unregister" => {
                let name = string(args.first().ok_or("wrapper protocol")?)?.to_ascii_lowercase();
                Ok(V::Bool(self.user_wrappers.remove(&name).is_some()))
            }
            "stream_wrapper_register" => self.register_user_wrapper(frame, args, line),
            _ => Err("wrapper operation".into()),
        }
    }

    fn register_user_wrapper(&mut self, frame: &Frame, args: &[V], line: Option<u32>) -> R<V> {
        let spelling = string(args.first().ok_or("wrapper protocol")?)?;
        let Some(name) = protocol(&spelling) else {
            self.unit_warning(frame, line, "stream_wrapper_register(): Invalid protocol scheme specified")?;
            return Ok(V::Bool(false));
        };
        if RESERVED.contains(&name.as_str()) || self.user_wrappers.contains_key(&name) {
            self.unit_warning(frame, line, &format!("stream_wrapper_register(): Protocol {name}:// is already defined."))?;
            return Ok(V::Bool(false));
        }
        if self.user_wrappers.len() >= 32 { return Err("wrapper count limit".into()); }
        let class = string(args.get(1).ok_or("wrapper class")?)?;
        self.ensure(&class)?;
        if !matches!(args.get(2), None | Some(V::Int(0))) {
            self.unit_warning(frame, line, "stream_wrapper_register(): URL wrappers are unavailable in the local request runtime")?;
            return Ok(V::Bool(false));
        }
        self.user_wrappers.insert(name, class);
        Ok(V::Bool(true))
    }

    pub(super) fn virtual_file_kind(&mut self, frame: &Frame, name: &str, check: &str) -> R<Option<V>> {
        let Some(scheme) = uri_protocol(name) else { return Ok(None) };
        let Some(class) = self.user_wrappers.get(&scheme).cloned() else { return Ok(None) };
        if name.len() > MAX_URI || name.contains('\0') { return Ok(Some(V::Bool(false))); }
        let wrapper = self.new_object(&class, vec![])?;
        let info = self.wrapper_call(frame, &wrapper, &class, "url_stat", vec![text(name)?, V::Int(2)], false)?;
        let Some(V::Array(info)) = info else { return Ok(Some(V::Bool(false))); };
        let mode = info.get(&Key::bytes(b"mode")).or_else(|| info.get(&Key::int(2)));
        let kind = match mode {
            Some(V::Int(mode)) => mode & 0o170000,
            _ => 0,
        };
        let result = match check {
            "is_file" => kind == 0o100000,
            "is_dir" => kind == 0o040000,
            _ => true,
        };
        Ok(Some(V::Bool(result)))
    }

    pub(super) fn uses_user_include(&self, name: &str) -> bool {
        if let Some(protocol) = uri_protocol(name) {
            return self.user_wrappers.contains_key(&protocol);
        }
        !name.starts_with(['.', '/']) && include_entries(&self.include_path).any(|path| {
            uri_protocol(path).is_some_and(|protocol| self.user_wrappers.contains_key(&protocol))
        })
    }

    pub(super) fn include_user_source(&mut self, frame: &mut Frame, operation: &str, name: &str) -> R<V> {
        let once = operation.ends_with("_once");
        let target = if uri_protocol(name).is_some() {
            name.to_owned()
        } else {
            let paths: Vec<_> = include_entries(&self.include_path).map(str::to_owned).collect();
            let mut selected = None;
            for path in paths {
                let Some(scheme) = uri_protocol(&path) else {
                    let candidate = Path::new(&path).join(name);
                    if let Some(local) = candidate.to_str() {
                        match self.load(frame, local, once) {
                            Err(error) if error == "module not found" || error == "outside local PHP file set" => {},
                            result => return result,
                        }
                    }
                    continue;
                };
                let Some(class) = self.user_wrappers.get(&scheme).cloned() else { continue };
                let candidate = format!("{}/{name}", path.trim_end_matches('/'));
                let wrapper = self.new_object(&class, vec![])?;
                if let Some(result) = self.wrapper_call(frame, &wrapper, &class, "url_stat", vec![text(&candidate)?, V::Int(2)], false)? {
                    if !matches!(result, V::Bool(false) | V::Null) {
                        selected = Some(candidate);
                        break;
                    }
                }
            }
            let Some(selected) = selected else {
                return self.include_failure(frame, operation, name, "No such file or directory");
            };
            selected
        };
        if target.len() > MAX_URI || target.contains('\0') { return Err("wrapper URI limit".into()); }
        let target_path = PathBuf::from(&target);
        if once && self.included.contains(&target_path) { return Ok(V::Bool(true)); }
        let scheme = uri_protocol(&target).ok_or("wrapper protocol")?;
        let class = self.user_wrappers.get(&scheme).cloned().ok_or("unknown wrapper")?;
        let Some((label, data)) = self.read_virtual_file(frame, &class, &target, true)? else {
            return self.include_failure(frame, operation, name, &format!("\"{class}::stream_open\" call failed"));
        };
        let label = Rc::new(PathBuf::from(label));
        if once && self.included.contains(label.as_ref()) { return Ok(V::Bool(true)); }
        if self.files.len() >= 512 { return Err("unit count".into()); }
        self.loads = self.loads.checked_add(1).filter(|count| *count <= 768).ok_or("unit load limit")?;
        if self.included.insert(label.clone()) {
            self.files.push(label.clone());
        }
        self.included.insert(Rc::new(target_path));
        self.run_loaded_unit(frame, label, data)
    }

    pub(super) fn virtual_file_contents(&mut self, frame: &Frame, name: &str) -> R<Option<V>> {
        let Some(scheme) = uri_protocol(name) else { return Ok(None) };
        let Some(class) = self.user_wrappers.get(&scheme).cloned() else { return Ok(None) };
        if name.len() > MAX_URI || name.contains('\0') { return Ok(Some(V::Bool(false))); }
        match self.read_virtual_file(frame, &class, name, false)? {
            Some((_, data)) => Ok(Some(V::Bytes(ByteString::from_bytes(&data, SOURCE_LIMIT).map_err(|_| "virtual file size")?))),
            None => {
                self.unit_warning(frame, None, &format!("file_get_contents({name}): Failed to open stream: \"{class}::stream_open\" call failed"))?;
                Ok(Some(V::Bool(false)))
            }
        }
    }

    fn read_virtual_file(&mut self, frame: &Frame, class: &str, target: &str, include: bool) -> R<Option<(String, Vec<u8>)>> {
        let object = self.new_object(class, vec![])?;
        let path = self.heap.reference_for(&V::Null).map_err(|_| "wrapper path reference")?;
        let args = vec![text(target)?, text("rb")?, V::Int(if include { 128 } else { 0 }), V::Reference(path)];
        let opened = self.wrapper_call(frame, &object, class, "stream_open", args, true)?;
        if !opened.as_ref().is_some_and(|value| matches!(value, V::Bool(true))) {
            return Ok(None);
        }
        self.wrapper_call(frame, &object, class, "stream_set_option", vec![V::Int(2), V::Int(0), V::Int(8192)], false)?;
        self.wrapper_call(frame, &object, class, "stream_stat", vec![], true)?;
        let mut data = Vec::new();
        let mut complete = false;
        for _ in 0..1024 {
            let result = self.wrapper_call(frame, &object, class, "stream_read", vec![V::Int(8192)], true)?;
            let piece = match result {
                Some(V::Bytes(value)) => value,
                Some(V::Bool(false)) | None => {
                    complete = true;
                    break;
                }
                _ => return Err("wrapper read must return a string or false".into()),
            };
            if piece.is_empty() {
                complete = true;
                break;
            }
            if piece.len() > 8192 { return Err("wrapper read length".into()); }
            self.remaining = self.remaining.checked_sub(piece.len()).ok_or("wrapper source limit")?;
            crate::memory::reserve(&mut data, piece.len(), SOURCE_LIMIT).map_err(|_| "wrapper source length")?;
            data.extend_from_slice(piece.as_bytes());
            let eof = self.wrapper_call(frame, &object, class, "stream_eof", vec![], false)?;
            if matches!(eof, Some(V::Bool(true))) {
                complete = true;
                break;
            }
        }
        self.wrapper_call(frame, &object, class, "stream_close", vec![], false)?;
        if !complete { return Err("wrapper read limit".into()); }
        let opened_path = V::Reference(path);
        let label = self.heap.dereference(&opened_path).map_err(|_| "wrapper path")?;
        let label = if let V::Bytes(label) = label {
            let label = std::str::from_utf8(label.as_bytes()).map_err(|_| "wrapper path bytes")?;
            if label.len() <= MAX_URI && !label.contains('\0') { label } else { target }
        } else {
            target
        };
        Ok(Some((label.into(), data)))
    }

    fn wrapper_call(&mut self, frame: &Frame, object: &V, class: &str, method: &str, args: Vec<V>, report_missing: bool) -> R<Option<V>> {
        if self.method(class, method).is_some() || self.method(class, "__call").is_some() {
            return self.dispatch(frame, object, method, args).map(Some);
        }
        if report_missing {
            self.unit_warning(frame, None, &format!("{class}::{method} is not implemented!"))?;
        }
        Ok(None)
    }
}
