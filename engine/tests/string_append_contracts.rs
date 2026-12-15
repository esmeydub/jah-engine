use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{ArrayMode, Error},
};

const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];

#[test]
fn string_append_raises_error_after_rhs_without_mutating_the_target() {
    let source = br#"<?php
        function rhs() {echo "rhs:";return "D";}
        $s="ABC"; $alias=&$s;
        try {$alias[]=rhs();} catch (Error $e) {echo $e->getMessage(),":",$s,":";}
        $a=["N"];
        try {$ignore=($a[0][]=rhs());} catch (Throwable $e) {echo $a[0],":";}
        $o=new stdClass(); $o->s="";
        try {$o->s[]=rhs();} catch (Error $e) {echo strlen($o->s),":";}
        $o->a=["P"];
        try {$o->a[0][]=rhs();} catch (Error $e) {echo $o->a[0],":";}
        $s[]=($s=[]);
        echo count($s),":",count($s[0]);
    "#;
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (outcome, fatal) = program.run_with_file(DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"/fixture.php", true);
        assert!(outcome.result.is_ok());
        assert!(fatal.is_none());
        assert_eq!(outcome.output, b"rhs:[] operator not supported for strings:ABC:rhs:N:rhs:0:rhs:P:1:0");
    }
}

#[test]
fn uncaught_append_uses_the_lvalue_line_and_preserves_the_prefix() {
    let source = b"<?php\n$s='ABC';\necho 'prefix';\n$s\n[]=\n'D';";
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (outcome, fatal) = program.run_with_file(DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"/fixture.php", true);
        assert_eq!(outcome.result.unwrap_err(), Error::StringAppend);
        assert_eq!(outcome.output, b"prefix");
        assert_eq!(fatal.unwrap(), b"\nFatal error: Uncaught Error: [] operator not supported for strings in /fixture.php:4\nStack trace:\n#0 {main}\n  thrown in /fixture.php on line 4\n");
    }
}
