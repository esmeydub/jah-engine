use super::{execute, Options};
use php_rust_engine::{
    compiler::Program,
    execution::units::{with_worker, Worker},
};
use std::{
    io::{self, BufRead, Read, Write},
    path::{Path, PathBuf},
};

pub(super) struct Session<'a> {
    pub units: &'a mut Worker,
    enabled: bool,
    program: Option<(PathBuf, Vec<u8>, Program)>,
    compiled: u64,
    hits: u64,
}

impl Session<'_> {
    pub fn lookup(&mut self, path: &Path, source: &[u8]) -> Option<&Program> {
        let (file, bytes, program) = self.program.as_ref()?;
        if path == file && source == bytes {
            self.hits += 1;
            return Some(program);
        }
        None
    }
    pub fn remember(&mut self, path: PathBuf, source: Vec<u8>, program: Program) -> &Program {
        self.compiled += 1;
        &self.program.insert((path, source, program)).2
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    fn serve(&mut self, options: Options) -> io::Result<()> {
        let mut input = io::stdin().lock();
        let mut out = io::stdout().lock();
        loop {
            let mut cmd = Vec::new();
            let n = input.by_ref().take(32).read_until(b'\n', &mut cmd)?;
            if n == 0 || cmd == b"QUIT\n" {
                return Ok(());
            }
            let mut body = Vec::new();
            let mut errors = Vec::new();
            let status = match cmd.as_slice() {
                b"RUN\n" => match execute(&options, Some(self), &mut body, None) {
                    Ok(status) => status as u8,
                    Err(e) => {
                        writeln!(errors, "{e}")?;
                        1
                    }
                },
                b"STATS\n" => {
                    writeln!(
                        body,
                        "enabled={} programs={} compiled={} program_hits={} {}",
                        u8::from(self.enabled),
                        usize::from(self.program.is_some()),
                        self.compiled,
                        self.hits,
                        self.units.stats()
                    )?;
                    0
                }
                b"CLEAR\n" => {
                    self.units.clear();
                    self.program = None;
                    self.hits = 0;
                    self.compiled = 0;
                    0
                }
                _ => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "invalid worker command",
                    ))
                }
            };
            writeln!(out, "{status} {} {}", body.len(), errors.len())?;
            out.write_all(&body)?;
            out.write_all(&errors)?;
            out.flush()?;
        }
    }
}
pub(super) fn run(options: Options, enabled: bool) -> Result<(), String> {
    with_worker(enabled, move |units| {
        Session {
            units,
            enabled,
            program: None,
            hits: 0,
            compiled: 0,
        }
        .serve(options)
        .map_err(|e| e.to_string())
    })
}
