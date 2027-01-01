//! Resolve a local include and read fresh, budgeted bytes before executing it.
use super::*;
use std::fs::{File, Metadata};

struct LocalFile {
    path: PathBuf,
    info: Metadata,
    // The Linux path descriptor holds the identity verified during resolution.
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    descriptor: Option<File>,
}

impl LocalFile {
    fn resolve(candidate: &Path, root: &Path) -> R<Self> {
        #[cfg(all(
            target_os = "linux",
            any(target_arch = "x86_64", target_arch = "aarch64")
        ))]
        if let Some((path, descriptor)) = pinned::resolve(candidate) {
            Self::validate_path(&path, root)?;
            let info = descriptor.metadata().map_err(|_| "module file type")?;
            let mut file = Self::regular(path, info)?;
            file.descriptor = Some(descriptor);
            return Ok(file);
        }

        let path = candidate
            .canonicalize()
            .map_err(|error| match error.kind() {
                std::io::ErrorKind::NotFound => "module not found",
                std::io::ErrorKind::PermissionDenied => "module permission denied",
                _ => "module path could not be resolved",
            })?;
        Self::validate_path(&path, root)?;
        let info = path.metadata().map_err(|_| "module file type")?;
        Self::regular(path, info)
    }

    fn validate_path(path: &Path, root: &Path) -> R<()> {
        if !path.starts_with(root) {
            return Err("outside local PHP file set".into());
        }
        if !matches!(
            path.extension().and_then(|part| part.to_str()),
            Some("php" | "inc" | "phtml")
        ) {
            return Err("module file type".into());
        }
        Ok(())
    }

    fn regular(path: PathBuf, info: Metadata) -> R<Self> {
        if !info.is_file() {
            return Err("module file type".into());
        }
        Ok(Self {
            path,
            info,
            #[cfg(all(
                target_os = "linux",
                any(target_arch = "x86_64", target_arch = "aarch64")
            ))]
            descriptor: None,
        })
    }

    fn open(&self, candidate: &Path, root: &Path) -> R<File> {
        #[cfg(all(
            target_os = "linux",
            any(target_arch = "x86_64", target_arch = "aarch64")
        ))]
        if let Some(descriptor) = &self.descriptor {
            if let Ok(file) = pinned::open(descriptor) {
                return Ok(file);
            }
            let path = candidate.canonicalize().map_err(|_| "module read")?;
            Self::validate_path(&path, root)?;
            if path != self.path || !path.is_file() {
                return Err("module read".into());
            }
        }
        #[cfg(not(all(
            target_os = "linux",
            any(target_arch = "x86_64", target_arch = "aarch64")
        )))]
        let _ = (candidate, root);
        File::open(&self.path).map_err(|_| "module read".into())
    }
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod pinned {
    use super::{File, Path, PathBuf};
    use std::{
        fs::{self, OpenOptions},
        io,
        os::{
            fd::AsRawFd,
            unix::{ffi::OsStrExt, fs::OpenOptionsExt},
        },
    };

    // Linux O_PATH on x86-64 and AArch64. Opening the path alone does not
    // read file contents or open FIFOs or devices for I/O.
    const O_PATH: i32 = 0o10000000;

    fn proc_path<'a>(file: &File, path: &'a mut [u8; 32]) -> &'a Path {
        const PREFIX: &[u8] = b"/proc/self/fd/";
        let mut decimal = [0; 20];
        let number = crate::execution::integer_bytes(i64::from(file.as_raw_fd()), &mut decimal);
        let end = PREFIX.len() + number.len();
        path[..PREFIX.len()].copy_from_slice(PREFIX);
        path[PREFIX.len()..end].copy_from_slice(number);
        Path::new(std::ffi::OsStr::from_bytes(&path[..end]))
    }

    pub(super) fn resolve(candidate: &Path) -> Option<(PathBuf, File)> {
        let descriptor = OpenOptions::new()
            .read(true)
            .custom_flags(O_PATH)
            .open(candidate)
            .ok()?;
        let path = fs::read_link(proc_path(&descriptor, &mut [0; 32])).ok()?;
        // An unavailable procfs, non-path handle, or deleted file falls
        // through to standard canonicalization and its ordinary errors.
        if !path.is_absolute() || path.as_os_str().as_encoded_bytes().ends_with(b" (deleted)") {
            return None;
        }
        Some((path, descriptor))
    }

    pub(super) fn open(descriptor: &File) -> io::Result<File> {
        File::open(proc_path(descriptor, &mut [0; 32]))
    }
}

impl Request {
    pub(super) fn load(&mut self, frame: &mut Frame, name: &str, once: bool) -> R<V> {
        if name.contains("://") || name.len() > 4096 || name.is_empty() {
            return Err("invalid module path".into());
        }
        let parent = frame.ctx.file.parent().ok_or("unit folder")?;
        let candidate = crate::compiler::local_files::include_candidate(&self.root, parent, name);
        let local = LocalFile::resolve(&candidate, &self.root)?;
        let path = if let Some(previous) = self.included.get(&local.path) {
            if once {
                return Ok(V::Bool(true));
            }
            previous.clone()
        } else {
            if self.files.len() >= 512 {
                return Err("unit count".into());
            }
            let path = Rc::new(local.path.clone());
            self.included.insert(path.clone());
            self.files.push(path.clone());
            path
        };
        self.loads += 1;
        if self.loads > 768 {
            return Err("unit load limit".into());
        }
        let file = local.open(&candidate, &self.root)?;
        let data = self.read_module_bytes(file, &path, local.info.len())?;
        self.run_loaded_unit(frame, path, data)
    }

    pub(super) fn run_loaded_unit(
        &mut self,
        f: &mut Frame,
        path: Rc<PathBuf>,
        data: Vec<u8>,
    ) -> R<V> {
        let unit = self
            .units
            .prepare(data)
            .map_err(|e| format!("{} {e}", path.display()))?;
        let origin = self
            .call_trace
            .source_with_lines(path.clone(), unit.line_starts.clone());
        self.call_trace.register_declarations(origin, &unit);
        let old = std::mem::replace(
            &mut f.ctx,
            Context(Rc::new(Scope {
                file: path,
                source: Some(origin),
                ..Default::default()
            })),
        );
        let level = self.collect_at;
        let result = (|| {
            if self.depth == level + 1 && f.ctx.function.is_empty() && self.autoloading.is_empty() {
                if unit.globals {
                    self.bind_imports(f, &unit.code)?;
                }
                self.collect_at = self.depth + 1;
            }
            if unit.needs_load_preflight {
                self.validate_unit_initializers(&f.ctx, &unit.code)?;
                self.index_functions(&f.ctx, &unit.code)?;
            }
            self.block(f, &unit.code)
        })();
        self.collect_at = level;
        f.ctx = old;
        match result? {
            Flow::Return(v) => Ok(v),
            Flow::Next => Ok(V::Int(1)),
            _ => Err("invalid file flow".into()),
        }
    }
}
