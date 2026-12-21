//! Local, bounded SPL traversal. Filters call the PHP accept method.
use super::*;
#[derive(Default)]
pub(super) struct State {
    pub(super) inner: Vec<V>,
    files: Vec<PathBuf>,
    position: usize,
}
impl Request {
    pub(super) fn spl_base(&self, class: &str) -> Option<&'static str> {
        let mut current = class;
        loop {
            let key = current.to_ascii_lowercase();
            match key.as_str() {
                "recursivedirectoryiterator" => return Some("directory"),
                "splfileinfo" => return Some("file"),
                "filteriterator" => return Some("filter"),
                "recursiveiteratoriterator" => return Some("recursive"),
                "iteratoriterator" => return Some("iterator"),
                _ => current = &self.classes.get(&key)?.base,
            }
        }
    }
    pub(super) fn spl_construct(&mut self, id: ObjectId, kind: &str, args: Vec<V>) -> R<()> {
        let value = args.first().ok_or("iterator argument")?;
        let mut state = State::default();
        if kind == "file" || kind == "directory" {
            let path = {
                let mut f = Frame::default();
                f.ctx.file = Rc::new(self.root.join("index.php"));
                self.path(&f, &string(value)?)?
            };
            if kind == "file" {
                state.files.push(path)
            } else {
                let flags = match args.get(1) {
                    Some(V::Int(n)) => *n,
                    None => 4096,
                    _ => return Err("directory flags".into()),
                };
                if flags & !4096 != 0 {
                    return Err("directory flags".into());
                }
                if flags & 4096 == 0 {
                    return Err("directory dot entries".into());
                }
                for entry in std::fs::read_dir(path).map_err(|_| "directory read")? {
                    let path = entry.map_err(|_| "directory entry")?.path();
                    if path.is_symlink() {
                        return Err("directory symlink".into());
                    }
                    if state.files.len() >= 1024 {
                        return Err("directory limit".into());
                    }
                    state.files.push(path)
                }
            }
        } else {
            if kind == "recursive" && !matches!(args.get(1), Some(V::Int(1))) {
                return Err("recursive traversal mode".into());
            }
            if !self.is_a(&self.object_class(value)?, "Iterator") {
                return Err("iterator required".into());
            }
            state.inner.push(value.share());
        }
        self.spl.insert(id, state);
        Ok(())
    }
    pub(super) fn spl_call(&mut self, id: ObjectId, kind: &str, name: &str, args: Vec<V>) -> R<V> {
        let state = self.spl.get_mut(&id).ok_or("uninitialized SPL object")?;
        let f = Frame::default();
        if kind == "directory" || kind == "file" {
            if kind == "directory" {
                match name {
                    "rewind" => {
                        state.position = 0;
                        return Ok(V::Null);
                    }
                    "next" => {
                        state.position = state.position.saturating_add(1);
                        return Ok(V::Null);
                    }
                    "valid" => return Ok(V::Bool(state.position < state.files.len())),
                    "getSubPath" => return text(""),
                    _ => {}
                }
            }
            let path = state
                .files
                .get(state.position)
                .ok_or("invalid file position")?
                .clone();
            let path_str = path.to_str().ok_or("path encoding")?;
            return match name {
                "current" => self.new_object("SplFileInfo", vec![text(path_str)?]),
                "key" | "getPathname" | "getRealPath" | "__toString" => text(path_str),
                "getPath" => text(path.parent().and_then(Path::to_str).ok_or("directory")?),
                "getFilename" | "getSubPathname" => text(
                    path.file_name()
                        .and_then(|x| x.to_str())
                        .ok_or("filename")?,
                ),
                "getExtension" => text(path.extension().and_then(|x| x.to_str()).unwrap_or("")),
                "hasChildren" | "isDir" => Ok(V::Bool(path.is_dir())),
                "isFile" => Ok(V::Bool(path.is_file())),
                "isLink" => Ok(V::Bool(path.is_symlink())),
                _ => Err(format!("SPL file method {name}")),
            };
        }
        let inner = state.inner.last().ok_or("missing iterator")?.share();
        if name == "getInnerIterator" {
            return Ok(inner);
        }
        if name == "getDepth" {
            return Ok(V::Int((state.inner.len() - 1) as i64));
        }
        if kind == "filter" && matches!(name, "next" | "rewind") {
            self.dispatch(&f, &inner, name, args)?;
            while yes(&self.dispatch(&f, &inner, "valid", vec![])?)? {
                if yes(&self.dispatch(&f, &V::Object(id), "accept", vec![])?)? {
                    break;
                }
                self.work = self.work.checked_sub(1).ok_or("filter limit")?;
                self.dispatch(&f, &inner, "next", vec![])?;
            }
            return Ok(V::Null);
        }
        if kind == "recursive"
            && name == "next"
            && yes(&self.dispatch(&f, &inner, "hasChildren", vec![])?)?
        {
            return Err("nested directory traversal".into());
        }
        self.dispatch(&f, &inner, name, args)
    }
}
