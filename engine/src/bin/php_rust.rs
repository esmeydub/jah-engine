#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile_file, DEFAULT_LIMITS, OUTPUT_LIMIT, SOURCE_LIMIT}, ini::Settings, Value};
use std::io::{Read, Write};
use php_rust_engine::execution::ArrayMode;
fn run() -> Result<(),String> {
    let mut inspect=false;
    let mut php_fatal=false;
    let mut mode=ArrayMode::Contiguous;
    let mut path=None;
    let mut settings = Settings::displayed();
    let mut set_ini = false;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if path.is_some(){return Err("unexpected argument".into());}
        if arg.as_os_str()==std::ffi::OsStr::new("--inspect-return") && !inspect {inspect=true;}
        else if arg.as_os_str()==std::ffi::OsStr::new("--php-fatal") && !php_fatal {php_fatal=true;}
        else if arg.as_os_str()==std::ffi::OsStr::new("--segmented-arrays") && mode==ArrayMode::Contiguous {mode=ArrayMode::Segmented;}
        else if arg == "-d" {
            let assignment = args.next().ok_or("expected -d directive=value")?;
            settings.apply(assignment.to_str().ok_or("INI assignment must be UTF-8")?)?;
            set_ini = true;
        }
        else if arg.to_string_lossy().starts_with('-'){return Err("unknown or duplicate option".into());}
        else {path=Some(arg);}
    }
    let path=path.ok_or("usage: php_rust [--inspect-return] [--segmented-arrays] [--php-fatal] [-d directive=value] FILE")?;
    let file=std::fs::File::open(&path).map_err(|e|e.to_string())?;
    if !file.metadata().map_err(|e|e.to_string())?.is_file(){return Err("regular file required".into());}
    let mut source=Vec::new();source.try_reserve_exact(SOURCE_LIMIT+1).map_err(|_|"source reservation")?;
    file.take((SOURCE_LIMIT+1) as u64).read_to_end(&mut source).map_err(|e|e.to_string())?;
    let diagnostic_profile = php_fatal || set_ini;
    let absolute = std::fs::canonicalize(&path).map_err(|e| e.to_string())?;
    let program = match compile_file(&source, &absolute, DEFAULT_LIMITS, diagnostic_profile) {
        Ok(program) => program,
        Err(error) => {
            if let Some(diagnostic) = error.declaration.filter(|_| php_fatal) {
                if settings.displays(Settings::E_DEPRECATED) && !error.prior_deprecations.is_empty() {
                    let mut stdout=std::io::stdout().lock();
                    for (offset,message) in error.prior_deprecations {
                        let line=1+source[..offset].iter().enumerate().filter(|&(i,b)| *b==b'\n'||(*b==b'\r'&&source.get(i+1)!=Some(&b'\n'))).count();
                        stdout.write_all(b"\nDeprecated: ").and_then(|_|stdout.write_all(message))
                            .and_then(|_|stdout.write_all(b" in ")).and_then(|_|stdout.write_all(absolute.as_os_str().as_encoded_bytes()))
                            .and_then(|_|writeln!(stdout," on line {line}")).map_err(|e|e.to_string())?;
                    }
                    stdout.flush().map_err(|e|e.to_string())?;
                }
                let severity = if diagnostic.parse { Settings::E_PARSE } else { Settings::E_COMPILE_ERROR };
                if settings.displays(severity) {
                    let prefix = if diagnostic.parse { b"\nParse error: ".as_slice() } else { b"\nFatal error: " };
                    let before = &source[..error.offset];
                    let line = 1 + before.iter().enumerate().filter(|&(i, byte)| {
                        *byte == b'\n' || (*byte == b'\r' && source.get(i + 1) != Some(&b'\n'))
                    }).count();
                    let (file,line) = if diagnostic.active_file {
                        (absolute.as_os_str().as_encoded_bytes(), line)
                    } else { (b"[no active file]".as_slice(), 0) };
                    let mut stdout = std::io::stdout().lock();
                    stdout.write_all(prefix)
                        .and_then(|_| stdout.write_all(diagnostic.message.as_bytes()))
                        .and_then(|_| stdout.write_all(b" in "))
                        .and_then(|_| stdout.write_all(file))
                        .and_then(|_| writeln!(stdout, " on line {line}"))
                        .and_then(|_| stdout.flush())
                        .map_err(|e| e.to_string())?;
                }
                std::process::exit(255);
            }
            return Err(format!("compile error at byte {}: {}", error.offset, error.message));
        }
    };
    let (outcome, fatal) = program.run_with_settings(
        DEFAULT_LIMITS, OUTPUT_LIMIT, mode, absolute.as_os_str().as_encoded_bytes(), php_fatal, diagnostic_profile.then_some(settings),
    );
    let mut record = Inspection(Vec::new());
    if let (true, Ok(result)) = (inspect, &outcome.result) {
        let mut remaining = 1_048_576;
        inspect_value(&mut record, result, &mut remaining).map_err(|e| e.to_string())?;
    }
    {
        let mut stdout = std::io::stdout().lock();
        stdout.write_all(&outcome.output).map_err(|e| e.to_string())?;
        if let Some(bytes) = &fatal {
            if settings.displays(Settings::E_ERROR) { stdout.write_all(bytes).map_err(|e| e.to_string())?; }
        }
        stdout.flush().map_err(|e| e.to_string())?;
    }
    if fatal.is_some() { std::process::exit(255); }
    if let Err(php_rust_engine::execution::Error::ExitStatus(code))=outcome.result {std::process::exit(code);}
    outcome.result.map_err(|error| format!("execution error: {error:?}"))?;
    if inspect { std::io::stderr().lock().write_all(&record.0).map_err(|e| e.to_string())?; }
    Ok(())
}
fn hex(out:&mut impl Write, bytes:&[u8])->std::io::Result<()> {for b in bytes {write!(out,"{b:02x}")?;} Ok(())}
fn inspect_scalar(out:&mut impl Write,v:&Value)->std::io::Result<()> {
    match v {
        Value::Int(n)=>writeln!(out,"integer:{n}"),Value::Float(n)=>writeln!(out,"double:{:016x}",n.to_bits()),
        Value::Bool(n)=>writeln!(out,"boolean:{}",u8::from(*n)),Value::Null=>writeln!(out,"NULL:null"),
        Value::Bytes(b)=>{write!(out,"string:{}:",b.len())?;hex(out,b.as_bytes())?;writeln!(out)},
        _=>Err(std::io::Error::new(std::io::ErrorKind::InvalidData,"unsupported scalar result")),
    }
}
struct Inspection(Vec<u8>);
impl Write for Inspection {
    fn write(&mut self, b:&[u8])->std::io::Result<usize> {
        let error=||std::io::Error::other("inspection byte limit or reservation");
        if b.len()>16*1024*1024-self.0.len(){return Err(error());}
        self.0.try_reserve(b.len()).map_err(|_|error())?;
        self.0.extend_from_slice(b);Ok(b.len())
    }
    fn flush(&mut self)->std::io::Result<()> {Ok(())}
}
fn inspect_value(out:&mut impl Write,v:&Value,remaining:&mut usize)->std::io::Result<()> {
    *remaining=remaining.checked_sub(1).ok_or_else(||std::io::Error::other("inspection node limit"))?;
    if let Value::Array(a)=v {
        writeln!(out,"array:{}",a.len())?;
        for i in 0..a.len(){
            let (k,v)=a.entry(i).ok_or_else(||std::io::Error::new(std::io::ErrorKind::InvalidData,"array entry invariant"))?;
            if let Some(n)=k.as_int(){write!(out,"i:{n}=")?;}else if let Some(b)=k.as_bytes(){write!(out,"s:")?;hex(out,b)?;write!(out,"=")?;}
            else{return Err(std::io::Error::new(std::io::ErrorKind::InvalidData,"array key invariant"));}
            inspect_value(out,v,remaining)?;
        }
        Ok(())
    }else{inspect_scalar(out,v)}
}
fn main(){if let Err(e)=run(){eprintln!("{e}");std::process::exit(1);}}
