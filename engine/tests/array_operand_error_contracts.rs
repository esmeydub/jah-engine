use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{ArrayMode, Error},
};

const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];

#[test]
fn rejected_compound_operation_preserves_alias_and_side_effects() {
    let source = br#"<?php
        function rhs(){echo "rhs:";return "x";}
        $a=[5]; $alias=&$a;
        try {$alias += rhs();}
        catch (Exception) {echo "wrong";}
        catch (TypeError $e) {echo $e->getMessage(),":",$a[0],":";}
        $alias += [1=>9];
        echo $a[1];
    "#;
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (outcome, fatal) = program.run_with_file(DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"/fixture.php", true);
        assert!(outcome.result.is_ok());
        assert!(fatal.is_none());
        assert_eq!(outcome.output, b"rhs:Unsupported operand types: array + string:5:9");
    }
}

#[test]
fn fatal_array_operand_keeps_user_class_spelling_and_operand_order() {
    let source = b"<?php\nclass Example {}\n$o=new Example();\necho 'prefix';\necho $o * [];";
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (outcome, fatal) = program.run_with_file(DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"/fixture.php", true);
        assert_eq!(outcome.result.unwrap_err(), Error::UnsupportedValue);
        assert_eq!(outcome.output, b"prefix");
        assert_eq!(fatal.unwrap(), b"\nFatal error: Uncaught TypeError: Unsupported operand types: Example * array in /fixture.php:5\nStack trace:\n#0 {main}\n  thrown in /fixture.php on line 5\n");
    }
}
