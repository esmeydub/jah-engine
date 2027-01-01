#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile_file, DEFAULT_LIMITS, OUTPUT_LIMIT, SOURCE_LIMIT}, ini::Settings, Value};
use std::io::{Read, Write};
use php_rust_engine::execution::ArrayMode;
#[path="php_rust/worker.rs"]
mod worker;
#[path="php_rust/routing.rs"]
mod routing;
#[cfg(feature = "transformer-lab")]
use php_rust_engine::{transformer, execution::units::observation};
#[cfg(feature = "transformer-lab")]
type LabMeasurement = observation::Measurement;
#[cfg(not(feature = "transformer-lab"))]
type LabMeasurement = ();
struct Options {
    path: std::ffi::OsString,
    mode: ArrayMode,
    settings: Settings,
    php_fatal: bool,
    set_ini: bool,
    predict: bool,
    inspect: bool,
    report: bool,
}
fn run() -> Result<(),String> {
    #[cfg(feature = "transformer-lab")]
    let mut observe=false;
    #[cfg(feature = "transformer-lab")]
    let mut guarded=false;
    #[cfg(feature = "transformer-lab")]
    let mut advice=false;
    #[cfg(feature = "transformer-lab")]
    let mut sample=false;
    let mut resident=false;
    let mut no_cache=false;
    let mut inspect=false;
    let mut predict=true;
    let mut report=false;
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
        else if arg == "--no-predictor" && predict {predict=false;}
        else if arg == "--predictor-stats" && !report {report=true;}
        else if arg == "--worker" && !resident {resident=true;}
        else if arg == "--no-cache" && !no_cache {no_cache=true;}
        else if arg == "-d" {
            let assignment = args.next().ok_or("expected -d directive=value")?;
            settings.apply(assignment.to_str().ok_or("INI assignment must be UTF-8")?)?;
            set_ini = true;
        }
        else if arg.to_string_lossy().starts_with('-'){
            #[cfg(feature = "transformer-lab")]
            match arg.to_str() {
                Some("--transformer-observe") if !observe => { observe=true; continue; }
                Some("--transformer-guarded") if !guarded => { guarded=true; continue; }
                Some("--transformer-sample") if !sample => { sample=true; continue; }
                Some("--transformer-report") if !advice => { advice=true; continue; }
                _ => {}
            }
            return Err("unknown or duplicate option".into());
        }
        else {path=Some(arg);}
    }
    let path=path.ok_or("usage: php_rust [--worker [--no-cache]] [--inspect-return] [--segmented-arrays] [--php-fatal] [--no-predictor] [--predictor-stats] [-d directive=value] FILE")?;
    #[cfg(feature = "transformer-lab")]
    {
        if sample && !observe {return Err("sample requires observation".into());}
        if observe && guarded {return Err("select one Transformer mode".into());}
        let enabled=observe || guarded;
        if advice && !enabled {
            return Err("--transformer-report requires --transformer-observe or --transformer-guarded".into());
        }
        if enabled && (resident || inspect || report || !predict) {
            return Err("observation requires a single CLI request with Predictor and no other reports".into());
        }
    }
    let options=Options{path,mode,settings,php_fatal,set_ini,predict,inspect,report};
    if resident {
        if inspect || report {return Err("worker requires framed output".into());}
        return worker::run(options,!no_cache);
    }
    if no_cache {return Err("--no-cache requires --worker".into());}
    #[cfg(not(feature = "transformer-lab"))]
    let status=execute(&options,None,&mut std::io::stdout().lock(),None)?;
    #[cfg(feature = "transformer-lab")]
    let status={
        let mut signals = observation::Measurement{guarded,..Default::default()};
        // An empty validated readout requires no request-side profiling.
        let profile = observe || guarded;
        let status=execute(&options,None,&mut std::io::stdout().lock(),profile.then_some(&mut signals))?;
        if observe && status == 0 {
            // The request has ended and its thread is joined. Nothing consumes
            // the result except this optional diagnostic on the parent CLI.
            let note = std::hint::black_box(transformer::observe(signals.signals));
            if advice {
                let _ = std::io::stderr().lock().write_all(note.message());
            }
            if sample {
                let [depth, methods, units, work] = signals.training;
                let _ = writeln!(std::io::stderr().lock(), "training v2 {depth} {methods} {units} {work}");
            }
        }
        if guarded && advice && status == 0 {
            let _ = std::io::stderr().lock().write_all(signals.outcome.message());
        }
        status
    };
    if status!=0 {std::process::exit(status);}
    Ok(())
}

fn execute(options:&Options, mut session:Option<&mut worker::Session>, stdout:&mut dyn Write, _observation:Option<&mut LabMeasurement>)->Result<i32,String> {
    let Options{ref path,mode,settings,php_fatal,set_ini,predict,inspect,report}=*options;
    #[cfg(feature = "transformer-lab")]
    let mut observation = _observation;
    let unit_settings = settings.with_native_fatal(php_fatal);
    #[allow(unused_mut)]
    let mut run_units=|source,file,worker:Option<&mut worker::Session>| match worker {
        Some(w)=>w.units.run_status(source,file,mode,unit_settings,predict),
        #[cfg(feature = "transformer-lab")]
        None if observation.is_some() => {
            let (result, signals) = observation::run_mode(source,file,mode,settings,observation.as_ref().is_some_and(|m|m.guarded))?;
            if let Some(out) = observation.take() { *out = signals; }
            Ok(result)
        }
        None=>php_rust_engine::execution::units::run_configured_status(source,file,mode,unit_settings,predict,report),
    };
    let file=std::fs::File::open(&path).map_err(|e|e.to_string())?;
    let metadata=file.metadata().map_err(|e|e.to_string())?;
    if !metadata.is_file(){return Err("regular file required".into());}
    let mut source=Vec::new();source.try_reserve_exact(metadata.len().min(SOURCE_LIMIT as u64) as usize+1).map_err(|_|"source reservation")?;
    file.take((SOURCE_LIMIT+1) as u64).read_to_end(&mut source).map_err(|e|e.to_string())?;
    let diagnostic_profile = php_fatal || set_ini;
    let absolute = std::fs::canonicalize(&path).map_err(|e| e.to_string())?;
    match php_rust_engine::compiler::link_local_files(&source,&absolute) {
        Ok(Some(linked))=>source=linked,
        Ok(None)=>{},
        Err(e) if !inspect && matches!(e.message,"mixed include opening"|"mixed include closing"|"include requires statement boundary"|"scoped included file list unsupported"|"unsupported include context"|"nonterminal file return"|"conditional or scoped include unsupported"|"dynamic local path unsupported"|"local include unavailable"|"conditional file load"|"separate namespace unit") &&
            source.windows(7).any(|w| w.eq_ignore_ascii_case(b"require") || w.eq_ignore_ascii_case(b"include")) => {
            let (output,status)=run_units(source,absolute,session)
                .map_err(|why|format!("compile error at byte {}: {}",e.offset,why))?;
            stdout.write_all(&output).map_err(|e|e.to_string())?;
            return Ok(status);
        }
        Err(e)=>return Err(format!("compile error at byte {}: {}",e.offset,e.message)),
    }
    // Local linking must read and validate dependencies even on a hit.
    if let Some(program)=session.as_deref_mut().and_then(|w|w.lookup(&absolute,&source)){
        return run_program(program,&absolute,options,stdout);
    }
    let program = match compile_file(&source, &absolute, DEFAULT_LIMITS, diagnostic_profile) {
        Ok(program) if !inspect && (settings.filters_repeated_errors() || program.needs_class_defaults() || program.needs_hook_dispatch() || program.needs_generator_spread() || program.needs_generator_dispatch() || program.needs_typed_property_aliases() || program.needs_callback_dispatch() || program.needs_nullsafe_unwind()) => {
            let (output,status)=run_units(source,absolute,session).map_err(|why|format!("execution error: {why}"))?;
            stdout.write_all(&output).map_err(|e|e.to_string())?;
            return Ok(status);
        }
        Ok(program) => program,
        Err(error) => {
            if let Some(diagnostic) = error.declaration.filter(|_| php_fatal) {
                if settings.displays(Settings::E_DEPRECATED) && !error.prior_deprecations.is_empty() {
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
                    stdout.write_all(prefix)
                        .and_then(|_| stdout.write_all(diagnostic.message.as_bytes()))
                        .and_then(|_| stdout.write_all(b" in "))
                        .and_then(|_| stdout.write_all(file))
                        .and_then(|_| writeln!(stdout, " on line {line}"))
                        .and_then(|_| stdout.flush())
                        .map_err(|e| e.to_string())?;
                }
                return Ok(255);
            }
            if !inspect && error.prior_deprecations.is_empty()
                && routing::supports(error.message, source.get(error.offset..).unwrap_or_default(), &source) {
                let (output,status)=run_units(source,absolute,session)
                    .map_err(|why|format!("compile error at byte {}: {}",error.offset,why))?;
                stdout.write_all(&output).map_err(|e|e.to_string())?;
            return Ok(status);
            }
            return Err(format!("compile error at byte {}: {}", error.offset, error.message));
        }
    };
    if let Some(w)=session.filter(|w|w.enabled()) {
        let program=w.remember(absolute.clone(),source,program);
        return run_program(program,&absolute,options,stdout);
    }
    run_program(&program,&absolute,options,stdout)
}

fn run_program(program:&php_rust_engine::compiler::Program,absolute:&std::path::Path,options:&Options,stdout:&mut dyn Write)->Result<i32,String>{
    let Options{mode,settings,php_fatal,set_ini,inspect,..}=*options;
    let diagnostic_profile=php_fatal || set_ini;
    let (outcome, fatal) = program.run_with_settings(
        DEFAULT_LIMITS, OUTPUT_LIMIT, mode, absolute.as_os_str().as_encoded_bytes(), php_fatal, diagnostic_profile.then_some(settings),
    );
    let mut record = Inspection(Vec::new());
    if let (true, Ok(result)) = (inspect, &outcome.result) {
        let mut remaining = 1_048_576;
        inspect_value(&mut record, result, &mut remaining).map_err(|e| e.to_string())?;
    }
    {
        stdout.write_all(&outcome.output).map_err(|e| e.to_string())?;
        if let Some(bytes) = &fatal {
            if settings.displays(Settings::E_ERROR) { stdout.write_all(bytes).map_err(|e| e.to_string())?; }
        }
        stdout.flush().map_err(|e| e.to_string())?;
    }
    if fatal.is_some() { return Ok(255); }
    if let Err(php_rust_engine::execution::Error::ExitStatus(code))=outcome.result {return Ok(code);}
    outcome.result.map_err(|error| format!("execution error: {error:?}"))?;
    if inspect { std::io::stderr().lock().write_all(&record.0).map_err(|e| e.to_string())?; }
    Ok(0)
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
