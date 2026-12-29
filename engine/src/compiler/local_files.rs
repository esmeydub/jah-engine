//! Link unconditional local include statements in the CLI's closed file set.
//! Use the ordinary lexer (including comments, quotes and heredocs) to find
//! boundaries. All executable statements still go through the compiler and VM.
use super::{err, lex_mode, open_tag, string_literal, CompileError, Token, K, SOURCE_LIMIT};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};
use K::*;

type Result<T> = std::result::Result<T, CompileError>;
const FILES: usize = 64;
const DEPTH: usize = 12;
const PATH_LIMIT: usize = 4096;

fn put(out: &mut Vec<u8>, part: &[u8]) -> Result<()> {
    crate::memory::reserve(out, part.len(), SOURCE_LIMIT)
        .map_err(|_| err(0, "linked source limit"))?;
    out.extend_from_slice(part);
    Ok(())
}
fn quote(out: &mut Vec<u8>, part: &[u8]) -> Result<()> {
    put(out, b"'")?;
    for b in part {
        if matches!(*b, b'\'' | b'\\') {
            put(out, b"\\")?;
        }
        put(out, std::slice::from_ref(b))?;
    }
    put(out, b"'")
}
fn bytes(p: &Path) -> &[u8] {
    p.as_os_str().as_encoded_bytes()
}
fn word(k: K<'_>, s: &[u8]) -> bool {
    matches!(k,Name(n) if n.eq_ignore_ascii_case(s))
}
fn op(k: K<'_>) -> bool {
    word(k, b"require")
        || word(k, b"require_once")
        || word(k, b"include")
        || word(k, b"include_once")
}
fn key<'a>(t: &[Token<'a>], i: usize) -> K<'a> {
    t.get(i).map_or(Eof, |x| x.k)
}

// In the closed file set the working directory is eligible only when
// it is the entry root. Explicit ./ and ../ do not search the caller.
// Both loaders still canonicalize and enforce containment before reading.
pub(crate) fn include_candidate(root: &Path, parent: &Path, name: &str) -> PathBuf {
    let path = Path::new(name);
    if parent != root && path.is_relative() && std::env::current_dir().is_ok_and(|cwd| cwd == root) {
        let first = root.join(path);
        if name.starts_with("./") || name.starts_with("../") || first.exists() {
            return first;
        }
    }
    parent.join(path)
}

struct Unit {
    root: PathBuf,
    seen: Vec<PathBuf>,
    remaining: usize,
    operations: usize,
}
impl Unit {
    fn path(
        &self,
        t: &[Token<'_>],
        mut i: usize,
        file: &Path,
        pos: usize,
    ) -> Result<(PathBuf, usize)> {
        let parent = file
            .parent()
            .ok_or_else(|| err(pos, "missing parent directory"))?;
        let mut buf = Vec::new();
        let parens = key(t, i) == Lp;
        i += usize::from(parens);
        loop {
            match key(t, i) {
                Str(raw, kind) => put(
                    &mut buf,
                    string_literal::decode(raw, kind, PATH_LIMIT, pos)?.as_bytes(),
                )?,
                k if word(k, b"__DIR__") => put(&mut buf, bytes(parent))?,
                k if word(k, b"__FILE__") => put(&mut buf, bytes(file))?,
                k if word(k, b"dirname")
                    && key(t, i + 1) == Lp
                    && word(key(t, i + 2), b"__FILE__")
                    && key(t, i + 3) == Rp =>
                {
                    put(&mut buf, bytes(parent))?;
                    i += 3;
                }
                _ => return Err(err(pos, "dynamic local path unsupported")),
            }
            i += 1;
            if key(t, i) != Dot {
                break;
            }
            i += 1;
        }
        if parens {
            if key(t, i) != Rp {
                return Err(err(pos, "unsupported path expression"));
            }
            i += 1;
        }
        if buf.is_empty()
            || buf.len() > PATH_LIMIT
            || buf.contains(&0)
            || buf.windows(3).any(|w| w == b"://")
        {
            return Err(err(pos, "invalid local path"));
        }
        let path = std::str::from_utf8(&buf).map_err(|_| err(pos, "path encoding"))?;
        let candidate = include_candidate(&self.root, parent, path);
        if !candidate.starts_with(&self.root) {
            return Err(err(pos, "outside local file root"));
        }
        Ok((candidate, i))
    }

    fn load(
        &mut self,
        p: &Path,
        once: bool,
        depth: usize,
        pos: usize,
    ) -> Result<(Vec<u8>, Vec<u8>)> {
        let real = fs::canonicalize(p).map_err(|_| err(pos, "local include unavailable"))?;
        if !real.starts_with(&self.root)
            || !matches!(
                real.extension().and_then(|s| s.to_str()),
                Some("php" | "inc" | "phtml")
            )
        {
            return Err(err(pos, "outside local PHP file set"));
        }
        if self.seen.contains(&real) {
            if once {
                return Ok((Vec::new(), b"true".to_vec()));
            }
        } else {
            crate::memory::reserve(&mut self.seen, 1, FILES)
                .map_err(|_| err(pos, "included file limit"))?;
            self.seen.push(real.clone());
        }
        if depth > DEPTH || !real.is_file() {
            return Err(err(pos, "local include depth or file type"));
        }
        let mut data = Vec::new();
        data.try_reserve_exact(self.remaining + 1)
            .map_err(|_| err(pos, "file reservation"))?;
        let read = fs::File::open(&real)
            .and_then(|f| f.take((self.remaining + 1) as u64).read_to_end(&mut data))
            .map_err(|_| err(pos, "local file read"))?;
        self.remaining = self
            .remaining
            .checked_sub(read)
            .ok_or_else(|| err(pos, "included bytes limit"))?;
        self.expand(&data, &real, depth)
            .map_err(|e| err(pos, e.message))
    }
    fn expand(&mut self, s: &[u8], file: &Path, depth: usize) -> Result<(Vec<u8>, Vec<u8>)> {
        let (ts, _) = lex_mode(s, true, true)?;
        let t = &ts[..];
        // A namespace declaration must stay local to the included file.
        if depth > 0 && ts.iter().any(|t| t.k == Namespace) {
            return Err(err(0, "separate namespace unit"));
        }
        let mut out = Vec::new();
        let mut result = b"1".to_vec();
        let mut cursor = 0;
        if depth != 0 {
            if s.is_empty() {
                return Ok((out, result));
            }
            if s.iter().all(|&b| b != b'<') || !s.windows(2).any(|w| w == b"<?") {
                put(&mut out, b"echo ")?;
                quote(&mut out, s)?;
                put(&mut out, b";")?;
                return Ok((out, result));
            }
            let Some((width, false)) = open_tag(s) else {
                return Err(err(0, "mixed include opening"));
            };
            cursor = width;
        }
        let mut i = 0usize;
        let mut level = 0usize;
        let mut prev = 0usize;
        let mut line = 1usize;
        let mut ret = None;
        let mut callable = None;
        let mut signature = false;
        let mut braces = 0usize;
        let mut arrow = false;
        while i < t.len() {
            let Token { k, pos } = t[i];
            let before = if i == 0 { Semi } else { t[i - 1].k };
            let bare = !matches!(
                before,
                Member | NullsafeMember | Scope | Function | NamespaceSeparator
            );
            if let Some((from, stop, empty)) = ret {
                if i == stop {
                    put(&mut out, &s[cursor..pos])?;
                    result = out.split_off(from);
                    if empty {
                        result = b"null".to_vec();
                    }
                    cursor = s.len();
                    break;
                }
            }
            if depth > 0 {
                match k {
                    Function if callable.is_none() => signature = true,
                    Lb if signature => {
                        callable = Some(level);
                        signature = false;
                    }
                    Semi => signature = false,
                    Rb if callable == level.checked_sub(1) => callable = None,
                    Return if level != 0 && callable.is_none() => {
                        return Err(err(pos, "conditional file return"))
                    }
                    _ => {}
                }
            }
            if depth > 0 && k == Semi && s.get(pos..pos + 2) == Some(b"?>") {
                if key(t, i + 1) != Eof {
                    return Err(err(pos, "mixed include closing"));
                }
                put(&mut out, &s[cursor..pos])?;
                put(&mut out, b";")?;
                cursor = s.len();
                break;
            }
            if depth > 0 && level == 0 && k == Return {
                if !matches!(before, Semi | Rb) || ret.is_some() {
                    return Err(err(pos, "conditional file return"));
                }
                let stop = (i + 1..t.len())
                    .find(|&j| key(t, j) == Semi)
                    .ok_or_else(|| err(pos, "unterminated file return"))?;
                if !t[stop + 1..].iter().all(|x| matches!(x.k, Semi | Eof)) {
                    return Err(err(pos, "nonterminal file return"));
                }
                put(&mut out, &s[cursor..pos])?;
                ret = Some((out.len(), stop, i + 1 == stop));
                cursor = pos + 6;
            }
            if bare && op(k) {
                if level != 0 || depth > DEPTH || ret.is_some() {
                    return Err(err(pos, "conditional or scoped include unsupported"));
                }
                let start = if matches!(before, Semi | Rb) {
                    i
                } else if before == Assign && i >= 2 && matches!(key(t, i - 2), Var(_)) {
                    i - 2
                } else if before == Echo {
                    i - 1
                } else {
                    return Err(err(pos, "unsupported include context"));
                };
                if start > 0 && !matches!(key(t, start - 1), Semi | Rb) {
                    return Err(err(pos, "conditional file load"));
                }
                let (p, next) = self.path(t, i + 1, file, pos)?;
                if key(t, next) != Semi {
                    return Err(err(pos, "include requires statement boundary"));
                }
                self.operations += 1;
                if self.operations > 128 {
                    return Err(err(pos, "include operation limit"));
                }
                let (body, value) = self.load(
                    &p,
                    word(k, b"require_once") || word(k, b"include_once"),
                    depth + 1,
                    pos,
                )?;
                put(&mut out, &s[cursor..t[start].pos])?;
                put(&mut out, b"\n")?;
                put(&mut out, &body)?;
                put(&mut out, b"\n")?;
                if start < i {
                    put(&mut out, &s[t[start].pos..pos])?;
                    put(&mut out, b"(")?;
                    put(&mut out, &value)?;
                    put(&mut out, b")")?;
                } else if value != b"1" && value != b"true" {
                    put(&mut out, b"(")?;
                    put(&mut out, &value)?;
                    put(&mut out, b")")?;
                }
                cursor = t[next].pos;
                i = next;
                continue;
            }
            if bare && word(k, b"file_exists") && key(t, i + 1) == Lp {
                let (p, next) = self.path(t, i + 1, file, pos)?;
                let yes = fs::canonicalize(p)
                    .ok()
                    .is_some_and(|p| p.starts_with(&self.root) && p.exists());
                put(&mut out, &s[cursor..pos])?;
                put(&mut out, if yes { b"true" } else { b"false" })?;
                cursor = t[next - 1].pos + 1;
                i = next;
                continue;
            }
            match k {
                Lb => braces += 1,
                Rb => {
                    braces = braces
                        .checked_sub(1)
                        .ok_or_else(|| err(pos, "unbalanced block"))?
                }
                Fn => arrow = true,
                Semi => arrow = false,
                _ => {}
            }
            if bare
                && (word(k, b"get_included_files") || word(k, b"get_required_files"))
                && key(t, i + 1) == Lp
                && key(t, i + 2) == Rp
            {
                if braces != 0 || arrow {
                    return Err(err(pos, "scoped included file list unsupported"));
                }
                put(&mut out, &s[cursor..pos])?;
                put(&mut out, b"[")?;
                for p in &self.seen {
                    quote(&mut out, bytes(p))?;
                    put(&mut out, b",")?;
                }
                put(&mut out, b"]")?;
                cursor = t[i + 2].pos + 1;
                i += 3;
                continue;
            }
            if bare
                && (word(k, b"__LINE__")
                    || depth > 0 && (word(k, b"__FILE__") || word(k, b"__DIR__")))
            {
                put(&mut out, &s[cursor..pos])?;
                if word(k, b"__LINE__") {
                    line += s[prev..pos].iter().filter(|&&b| b == b'\n').count();
                    prev = pos;
                    put(&mut out, line.to_string().as_bytes())?;
                } else {
                    let value = if word(k, b"__FILE__") {
                        file
                    } else {
                        file.parent().ok_or_else(|| err(pos, "missing parent"))?
                    };
                    quote(&mut out, bytes(value))?;
                }
                cursor = pos + if word(k, b"__DIR__") { 7 } else { 8 };
            }
            level = match k {
                Lp | Ls | Lb => level + 1,
                Rp | Rs | Rb => level
                    .checked_sub(1)
                    .ok_or_else(|| err(pos, "unbalanced include"))?,
                _ => level,
            };
            i += 1;
        }
        put(&mut out, &s[cursor..])?;
        if depth > 0 {
            put(&mut out, b"\n;")?
        }
        Ok((out, result))
    }
}

/// Only the file-backed CLI enables local file access. The in-memory compiler
/// remains independent of the machine's filesystem.
pub fn link_local_files(source: &[u8], file: &Path) -> Result<Option<Vec<u8>>> {
    if source.len() > SOURCE_LIMIT {
        return Err(err(0, "source limit"));
    }
    if !source.windows(7).any(|p| {
        p.eq_ignore_ascii_case(b"include")
            || p.eq_ignore_ascii_case(b"require")
            || p.eq_ignore_ascii_case(b"file_ex")
    }) {
        return Ok(None);
    }
    let Ok((ts, docs)) = lex_mode(source, true, true) else {
        return Ok(None);
    };
    if !ts.iter().any(|t| op(t.k) || word(t.k, b"file_exists")) {
        return Ok(None);
    }
    // Syntax errors in a document literal belong to the original source,
    // before executing any include. Keep the original diagnostic offsets.
    if super::document::prepare_all(&docs).is_err() {
        return Ok(None);
    }
    let namespaced = ts.iter().any(|t| t.k == Namespace);
    drop(ts);
    let root = file
        .parent()
        .ok_or_else(|| err(0, "source directory required"))?;
    let mut unit = Unit {
        root: root.to_path_buf(),
        seen: vec![file.to_path_buf()],
        remaining: SOURCE_LIMIT - source.len(),
        operations: 0,
    };
    let expanded = unit.expand(source, file, 0)?.0;
    if unit.seen.len() > 1 && namespaced {
        return Err(err(0, "separate namespace unit"));
    }
    Ok(Some(expanded))
}
