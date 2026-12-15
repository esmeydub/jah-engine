#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},Value};
#[test] fn hex(){let p=compile(b"<?php return 0xDE_AD;",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Int(57005)));}
#[test] fn hex_upper(){let p=compile(b"<?php return 0Xff;",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Int(255)));}
#[test] fn binary(){let p=compile(b"<?php return 0b1010_0101;",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Int(165)));}
#[test] fn binary_upper(){let p=compile(b"<?php return 0B11;",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Int(3)));}
#[test] fn octal(){let p=compile(b"<?php return 0o7_1;",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Int(57)));}
#[test] fn octal_upper(){let p=compile(b"<?php return 0O12;",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Int(10)));}
#[test] fn legacy_octal(){let p=compile(b"<?php return 0755;",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Int(493)));}
#[test] fn legacy_separator(){let p=compile(b"<?php return 0_7;",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Int(7)));}
#[test] fn decimal_separator(){let p=compile(b"<?php return 1_000_000;",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Int(1000000)));}
#[test] fn negative_radix(){let p=compile(b"<?php return -0x80;",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Int(-128)));}
#[test] fn max_hex(){let p=compile(b"<?php return 0x7fff_ffff_ffff_ffff;",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Int(9223372036854775807)));}
#[test] fn max_decimal(){let p=compile(b"<?php return 9_223_372_036_854_775_807;",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Int(9223372036854775807)));}
#[test] fn exponent(){let p=compile(b"<?php return 1e3;",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Float(x) if x.to_bits()==0x408f400000000000));}
#[test] fn exponent_signed(){let p=compile(b"<?php return 1.25E-2;",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Float(x) if x.to_bits()==0x3f8999999999999a));}
#[test] fn exponent_separator(){let p=compile(b"<?php return 1e0_2;",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Float(x) if x.to_bits()==0x4059000000000000));}
#[test] fn float_separator(){let p=compile(b"<?php return 1_2.5_0;",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Float(x) if x.to_bits()==0x4029000000000000));}
#[test] fn leading_dot(){let p=compile(b"<?php return .5;",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Float(x) if x.to_bits()==0x3fe0000000000000));}
#[test] fn trailing_dot(){let p=compile(b"<?php return 2.;",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Float(x) if x.to_bits()==0x4000000000000000));}
#[test] fn trailing_dot_exp(){let p=compile(b"<?php return 1.e2;",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Float(x) if x.to_bits()==0x4059000000000000));}
#[test] fn leading_zero_float(){let p=compile(b"<?php return 08.5;",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Float(x) if x.to_bits()==0x4021000000000000));}
#[test] fn signed_zero(){let p=compile(b"<?php return -0e0;",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Float(x) if x.to_bits()==0x8000000000000000));}
#[test] fn defaults(){let p=compile(b"<?php function f($a=0x10,$b=0b11){return $a+$b;}return f();",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Int(19)));}
#[test] fn array_keys(){let p=compile(b"<?php $a=[0x10=>1,0b10=>2];return $a[16]+$a[2];",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Int(3)));}
#[test] fn match_literal(){let p=compile(b"<?php return match(0o10){8=>1,default=>0};",DEFAULT_LIMITS).unwrap();assert!(matches!(p.run(DEFAULT_LIMITS,OUTPUT_LIMIT).unwrap().0,Value::Int(1)));}
#[test] fn reject_bad_hex(){assert!(compile(b"<?php return 0x;",DEFAULT_LIMITS).is_err());}
#[test] fn reject_bad_binary(){assert!(compile(b"<?php return 0b102;",DEFAULT_LIMITS).is_err());}
#[test] fn reject_bad_octal(){assert!(compile(b"<?php return 0o8;",DEFAULT_LIMITS).is_err());}
#[test] fn reject_bad_legacy(){assert!(compile(b"<?php return 09;",DEFAULT_LIMITS).is_err());}
#[test] fn reject_separator_double(){assert!(compile(b"<?php return 1__2;",DEFAULT_LIMITS).is_err());}
#[test] fn reject_separator_end(){assert!(compile(b"<?php return 1_;",DEFAULT_LIMITS).is_err());}
#[test] fn reject_separator_prefix(){assert!(compile(b"<?php return 0x_1;",DEFAULT_LIMITS).is_err());}
#[test] fn reject_separator_fraction(){assert!(compile(b"<?php return 1._5;",DEFAULT_LIMITS).is_err());}
#[test] fn reject_separator_exponent(){assert!(compile(b"<?php return 1e_2;",DEFAULT_LIMITS).is_err());}
#[test] fn reject_missing_exponent(){assert!(compile(b"<?php return 1e+;",DEFAULT_LIMITS).is_err());}
#[test] fn reject_int_overflow(){assert!(compile(b"<?php return 0x8000000000000000;",DEFAULT_LIMITS).is_err());}
#[test] fn reject_float_overflow(){assert!(compile(b"<?php return 1e999;",DEFAULT_LIMITS).is_err());}
#[test] fn reject_loop_radix(){assert!(compile(b"<?php while(true){break 0x1;}",DEFAULT_LIMITS).is_err());}
