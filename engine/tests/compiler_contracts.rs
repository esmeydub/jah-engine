use php_rust_engine::{compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT}, execution::{Error, Instruction}, Value};
fn run(s:&[u8])->(Value,Vec<u8>){compile(s,DEFAULT_LIMITS).unwrap().run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap()}
#[test] fn source_loop(){let (v,o)=run(b"<?php $i=0;$s=0;while($i<1000){$s=$s+$i;$i=$i+1;}echo $s;return $s;");assert!(matches!(v,Value::Int(499500)));assert_eq!(o.as_slice(),b"499500");}
#[test] fn precedence_and_branch(){let (v,o)=run(b"<?php if (2+3*4===14){echo 'ok';}else{echo 'bad';}return (2+3)*4;");assert!(matches!(v,Value::Int(20)));assert_eq!(o.as_slice(),b"ok");}
#[test] fn byte_strings(){let (v,o)=run(b"<?php $s='\x00\xff';echo $s.'x';return $s;");let Value::Bytes(s)=v else{panic!()};assert_eq!(s.as_bytes(),b"\0\xff");assert_eq!(o.as_slice(),b"\0\xffx");}
#[test] fn reject_outside_grammar(){for s in [b"<?php return 09;".as_slice(),b"<?php return 1--2;",b"<?php return 1<2<3;",b"<?php return 1===2===3;",b"<?php return; if(true){function x(){}}",b"<?php echo \"$x[$index]\";",b"<?php $GLOBALS=1;",b"<?php if(true){",b"<?php return 1; @",b"<?php return 0x_;",b"<?= 1",b"<?php if(true){} ?><?php else {}"]{assert!(compile(s,DEFAULT_LIMITS).is_err(),"{s:?}");}}
#[test] fn limits_and_depth(){let mut s=b"<?php return ".to_vec();s.extend_from_slice(&[b'(';100]);s.push(b'1');s.extend_from_slice(&[b')';100]);s.push(b';');assert!(compile(&s,DEFAULT_LIMITS).is_err());let mut l=DEFAULT_LIMITS;l.slots=1;assert!(compile(b"<?php return 1+2;",l).is_err());assert!(compile(&vec![b' ';65537],DEFAULT_LIMITS).is_err());}
#[test] fn errors_are_not_success(){let mut l=DEFAULT_LIMITS;l.steps=20;assert!(matches!(compile(b"<?php while(true){}",l).unwrap().run(l,10),Err(Error::StepLimit)));assert!(matches!(compile(b"<?php return $missing;",l).unwrap().run(l,10),Err(Error::UndefinedSlot)));assert!(compile(b"<?php echo 'abc';",l).unwrap().run(l,2).is_err());assert!(matches!(compile(b"<?php return 1/0;",l).unwrap().run(l,10),Err(Error::DivisionByZero)));}
#[test] fn implicit_return_and_signed_zero(){assert!(matches!(run(b"<?php ").0,Value::Int(1)));assert!(matches!(run(b"<?php return;").0,Value::Null));assert!(matches!(run(b"<?php return -0.0;").0,Value::Float(f) if f.to_bits()==(-0.0f64).to_bits()));}
#[test] fn integer_min_echo(){let (v,o)=run(b"<?php $a=-9223372036854775807-1;echo $a;return $a;");assert!(matches!(v,Value::Int(i64::MIN)));assert_eq!(o.as_slice(),b"-9223372036854775808");}

#[test]
fn print_precedence_and_conditional_effects() {
    let (value, output) = run(include_bytes!("../fixtures/source/print-precedence.php"));
    assert!(matches!(value, Value::Int(1)));
    assert_eq!(output, b"7:1:7:AB:1:CD:1");
}

#[test]
fn print_scalar_conversion_and_binary_output() {
    let (value, output) = run(include_bytes!("../fixtures/source/print-binary.php"));
    assert!(matches!(value, Value::Int(1)));
    assert_eq!(output, b"01:1:A\0B");
}

#[test]
fn print_validates_operands_and_shares_the_output_limit() {
    for source in [b"<?php print;".as_slice(), b"<?php print('a','b');"] {
        assert!(compile(source, DEFAULT_LIMITS).is_err());
    }
    let program = compile(b"<?php print '12';echo '3';", DEFAULT_LIMITS).unwrap();
    assert_eq!(program.run(DEFAULT_LIMITS, 3).unwrap().1, b"123");
    assert_eq!(program.run(DEFAULT_LIMITS, 2).unwrap_err(), Error::Data(php_rust_engine::DataError::LimitExceeded));
    let program = compile(b"<?php print 1 / 0;", DEFAULT_LIMITS).unwrap();
    assert_eq!(program.run(DEFAULT_LIMITS, OUTPUT_LIMIT).unwrap_err(), Error::DivisionByZero);
}

#[test]
fn discarded_expressions_preserve_effects_and_skip_unused_constants() {
    let source = br#"<?php
        $value = 5;
        ($value);
        ($value = 8);
        try { [1, 2] * $value; }
        catch (TypeError $error) { print $error->getMessage(); }
        finally { (print "|finally"); }
        "unused";
        return $value;
    "#;
    let (value, output) = run(source);
    assert!(matches!(value, Value::Int(8)));
    assert_eq!(output, b"Unsupported operand types: array * int|finally");
    let program = compile(b"<?php print 'a'; (99); return 7;", DEFAULT_LIMITS).unwrap();
    assert!(!program.instructions().iter().any(|instruction| matches!(
        instruction, Instruction::Const { value: Value::Int(99), .. }
    )));
    assert_eq!(program.instructions().iter().filter(|instruction| matches!(
        instruction, Instruction::Const { value: Value::Int(1), .. }
    )).count(), 1, "only the implicit program return may retain the constant 1");
    assert!(matches!(run(b"<?php $value = print 'a'; return $value;").0, Value::Int(1)));
    assert!(compile(b"<?php return 1; (09);", DEFAULT_LIMITS).is_err());
}

#[test]
fn expression_statements_start_with_variables_calls_and_match() {
    let source = br#"<?php
        function effect($text) { print $text; return 3; }
        $base = [4, 5];
        $copy = $base;
        $copy[0] + effect("a");
        effect("b") + 2;
        match (1) { 1 => effect("c") } + 2;
        $i = 0;
        $i++ + effect("d");
        ++$i + effect("e");
        $copy[0]++;
        echo $base[0], "|", $copy[0], "|", $i;
    "#;
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in [php_rust_engine::execution::ArrayMode::Contiguous, php_rust_engine::execution::ArrayMode::Segmented] {
        let (_, output) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(output, b"abcde4|5|2");
    }
    let program = compile(b"<?php strlen('a'); count([1]); return 7;", DEFAULT_LIMITS).unwrap();
    for instruction in program.instructions() {
        if let Instruction::StringLength { dst, .. } | Instruction::ArrayCount { dst, .. } = instruction {
            assert!(!program.instructions().iter().any(|next| matches!(
                next, Instruction::Clear { slot } if slot == dst
            )));
        }
    }
    let program = compile(b"<?php count(1);", DEFAULT_LIMITS).unwrap();
    assert!(matches!(program.run(DEFAULT_LIMITS, OUTPUT_LIMIT), Err(Error::UnsupportedOperands)));
}

#[test]
fn php_tags_and_short_echo_preserve_inline_bytes() {
    let (value, output) = run(include_bytes!("../fixtures/source/tags-inline.php"));
    assert!(matches!(value, Value::Int(1)));
    assert_eq!(output, b"a1b2c<?xml version=\"1.0\"?>\r\ntail");
    assert_eq!(run(b"<?PHP").1, b"");
    assert_eq!(run(b"before\0after").1, b"before\0after");
}

#[test]
fn inline_text_respects_control_flow_and_saved_frames() {
    let (value, output) = run(include_bytes!("../fixtures/source/tags-blocks.php"));
    assert!(matches!(value, Value::Int(1)));
    assert_eq!(output, b"no:4done");
    assert_eq!(run(b"<?php return 2 ?>not emitted").1, b"");
}

#[test]
fn closing_tag_ends_only_line_comments_at_the_script_boundary() {
    let (_, output) = run(include_bytes!("../fixtures/source/tags-comments.php"));
    assert_eq!(output, b"ABC?>D");
    assert_eq!(run(b"<?php // ?> html").1, b" html");
    assert_eq!(run(b"<?php echo 1 ?>").1, b"1");
    assert!(compile(b"<?php #[A] function f(){}", DEFAULT_LIMITS).is_err());
}

#[test]
fn inline_text_shares_the_script_output_budget() {
    let p = compile(b"ab<?=3?>cd", DEFAULT_LIMITS).unwrap();
    assert_eq!(p.run(DEFAULT_LIMITS, 5).unwrap().1, b"ab3cd");
    assert_eq!(p.run(DEFAULT_LIMITS, 4).unwrap_err(), Error::Data(php_rust_engine::DataError::LimitExceeded));
}

#[test]
fn var_dump_formats_scalars_and_returns_null() {
    let (value, output) = run(include_bytes!("../fixtures/source/dump-scalars.php"));
    assert!(matches!(value, Value::Null));
    assert_eq!(output, b"NULL\nbool(true)\nbool(false)\nint(-9223372036854775808)\nfloat(0.1)\nfloat(-0)\nfloat(1.0E-5)\nfloat(0.0001)\nfloat(10000000000000000)\nfloat(1.0E+17)\nfloat(5.0E-324)\nstring(3) \"A\0B\"\n");
}

#[test]
fn var_dump_captures_arguments_before_emitting() {
    let (value, output) = run(include_bytes!("../fixtures/source/dump-argument-order.php"));
    assert!(matches!(value, Value::Null));
    assert_eq!(output, b"argument:9\nint(1)\nint(9)\nint(9)\nfinal:9");
}

#[test]
fn var_dump_uses_existing_output_and_value_limits() {
    for source in [b"<?php var_dump();".as_slice(), b"<?php function VAR_DUMP($x){}"] {
        assert!(compile(source, DEFAULT_LIMITS).is_err());
    }
    let cases = [
        (b"<?php var_dump(new stdClass());".as_slice(), b"object(stdClass)#1 (0) {\n}\n".as_slice()),
        (b"<?php var_dump([1]);".as_slice(), b"array(1) {\n  [0]=>\n  int(1)\n}\n".as_slice()),
    ];
    for (source, expected) in cases {
        let program = compile(source, DEFAULT_LIMITS).unwrap();
        assert_eq!(program.run(DEFAULT_LIMITS, expected.len()).unwrap().1, expected);
        assert_eq!(program.run(DEFAULT_LIMITS, expected.len() - 1).unwrap_err(),
                   Error::Data(php_rust_engine::DataError::LimitExceeded));
    }
}

#[test]
fn raw_var_dump_validates_even_unreachable_operands() {
    use php_rust_engine::execution::{self, Instruction};
    for (args, expected) in [(vec![], Error::ArgumentCount), (vec![9], Error::InvalidSlot)] {
        let program = [
            Instruction::Const { dst: 0, value: Value::Int(1) },
            Instruction::Return { src: 0 },
            Instruction::VarDump { args },
        ];
        assert_eq!(execution::execute(&program, 1, DEFAULT_LIMITS).unwrap_err(), expected);
    }
}

#[test]
fn strlen_reports_bytes_and_tracks_copy_on_write() {
    let (value, output) = run(include_bytes!("../fixtures/source/strlen-binary.php"));
    assert!(matches!(value, Value::Int(7)));
    assert_eq!(output, b"3:4:2:0");
}

#[test]
fn strlen_scalar_coercion_does_not_allocate_a_php_string() {
    let mut limits = DEFAULT_LIMITS;
    limits.string_bytes = 0;
    let p = compile(b"<?php return strlen(-9223372036854775807 - 1);", limits).unwrap();
    assert!(matches!(p.run(limits, OUTPUT_LIMIT).unwrap().0, Value::Int(20)));
}

#[test]
fn strlen_validates_signature_and_rejects_unsupported_coercion() {
    for source in [
        b"<?php strlen();".as_slice(), b"<?php strlen('a','b');",
        b"<?php strlen(name:'a');", b"<?php function STRLEN($x){}",
    ] {
        assert!(compile(source, DEFAULT_LIMITS).is_err());
    }
    for source in [b"<?php return strlen([]);".as_slice(), b"<?php return strlen(null);"] {
        let p = compile(source, DEFAULT_LIMITS).unwrap();
        assert_eq!(p.run(DEFAULT_LIMITS, OUTPUT_LIMIT).unwrap_err(), Error::UnsupportedOperands);
    }
}

#[test]
fn raw_strlen_validates_unreachable_operands() {
    use php_rust_engine::execution::{self, Instruction};
    for (dst, src) in [(1, 0), (0, 1)] {
        let program = [
            Instruction::Const { dst: 0, value: Value::Int(1) },
            Instruction::Return { src: 0 },
            Instruction::StringLength { dst, src },
        ];
        assert_eq!(execution::execute(&program, 1, DEFAULT_LIMITS).unwrap_err(), Error::InvalidSlot);
    }
}

#[test]
fn terminal_error_preserves_numeric_and_general_output() {
    use php_rust_engine::execution::ArrayMode;
    let cases = [
        (b"<?php echo 7; $x=1/0; echo 8;".as_slice(), b"7".as_slice()),
        (b"<?php function f(){echo \"B\\0\";$x=1/0;}echo 'A';f();echo 'after';", b"AB\0"),
    ];
    for (source, expected) in cases {
        let program = compile(source, DEFAULT_LIMITS).unwrap();
        for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
            let outcome = program.run_capturing_output(DEFAULT_LIMITS, OUTPUT_LIMIT, mode);
            assert_eq!(outcome.result.unwrap_err(), Error::DivisionByZero);
            assert_eq!(outcome.output, expected);
        }
        assert_eq!(program.run(DEFAULT_LIMITS, OUTPUT_LIMIT).unwrap_err(), Error::DivisionByZero);
    }
}

#[test]
fn validation_failure_does_not_emit_output() {
    use php_rust_engine::execution::ArrayMode;
    let program = compile(b"<?php echo 'before'; return 7;", DEFAULT_LIMITS).unwrap();
    let mut limits = DEFAULT_LIMITS;
    limits.instructions = 1;
    let outcome = program.run_capturing_output(limits, OUTPUT_LIMIT, ArrayMode::Contiguous);
    assert_eq!(outcome.result.unwrap_err(), Error::ResourceLimit);
    assert!(outcome.output.is_empty());
}

#[test]
fn output_quota_preserves_only_committed_bytes() {
    use php_rust_engine::execution::ArrayMode;
    let program = compile(b"<?php echo 'abc'; echo 'def';", DEFAULT_LIMITS).unwrap();
    let outcome = program.run_capturing_output(DEFAULT_LIMITS, 5, ArrayMode::Contiguous);
    assert_eq!(outcome.result.unwrap_err(), Error::Data(php_rust_engine::DataError::LimitExceeded));
    assert_eq!(outcome.output, b"abc");
}

#[test]
fn successful_capture_preserves_the_legacy_result_contract() {
    use php_rust_engine::execution::ArrayMode;
    let program = compile(b"<?php echo 5; return 9;", DEFAULT_LIMITS).unwrap();
    let outcome = program.run_capturing_output(DEFAULT_LIMITS, OUTPUT_LIMIT, ArrayMode::Contiguous);
    let (result, output) = program.run(DEFAULT_LIMITS, OUTPUT_LIMIT).unwrap();
    assert!(matches!(outcome.result.unwrap(), Value::Int(9)));
    assert!(matches!(result, Value::Int(9)));
    assert_eq!(outcome.output, output);
}
