#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT}, execution::ArrayMode, Value};

const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];
fn bytes(src: &[u8], expected: &[u8], stdout: &[u8]) {
    let p = compile(src, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (v, o) = p.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        let Value::Bytes(b) = v else { panic!("expected byte string"); };
        assert_eq!(b.as_bytes(), expected, "source {src:?}");
        assert_eq!(o.as_slice(), stdout, "source {src:?}");
    }
}
#[test] fn controls() { bytes(br#"<?php return "\n\r\t\v\e\f";"#, b"\n\r\t\x0b\x1b\x0c", b""); }
#[test] fn binary_escapes() { bytes(br#"<?php return "\0\07\101\377\1234\x0\x41\Xff\x414";"#, b"\0\x07A\xffS4\0A\xffA4", b""); }
#[test] fn unknown_and_single() { bytes(br#"<?php return "\q\xG\8\uQ\U{41}\a\b".'\n\x41\$x';"#, br"\q\xG\8\uQ\U{41}\a\b\n\x41\$x", b""); }
#[test] fn unicode() { bytes(br#"<?php return "\u{0}\u{80}\u{800}\u{D800}\u{10ffff}";"#, b"\0\xc2\x80\xe0\xa0\x80\xed\xa0\x80\xf4\x8f\xbf\xbf", b""); }
#[test] fn raw_binary() { bytes(b"<?php return \"\x00\xff\xc0\";", b"\x00\xff\xc0", b""); }
#[test] fn static_dollars() { bytes(br#"<?php return "$5 \$x {\$x} \x24name \u{24}y";"#, b"$5 $x {$x} $name $y", b""); }
#[test] fn prefixed_defaults() { bytes(br#"<?php return f();function f($s=b"\0",$t=B'\n'){return $s.$t;}"#, b"\0\\n", b""); }
#[test] fn cow() { bytes(br#"<?php $a="\0A";$b=$a;$b.="\xff";echo $a;return $b;"#, b"\0A\xff", b"\0A"); }
#[test] fn decoded_key() { let p=compile(br#"<?php $a=["\0\xff"=>7];return $a["\x00\377"];"#,DEFAULT_LIMITS).unwrap();for mode in MODES {assert!(matches!(p.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap().0,Value::Int(7)));} }
#[test] fn exact_limits() {
    let mut l=DEFAULT_LIMITS;l.string_bytes=1;
    assert!(compile(br#"<?php return "\x41";"#,l).is_ok());
    assert!(compile(br#"<?php return "\u{80}";"#,l).is_err());
    assert!(compile(br#"<?php function f($x="ab"){}"#,l).is_err());
    let p=compile(br#"<?php echo "\xff\0";"#,DEFAULT_LIMITS).unwrap();
    assert!(p.run(DEFAULT_LIMITS,1).is_err());
}
#[test] fn reject_unsupported() {
    for src in [br#"<?php return "${x}";"#.as_slice(),br#"<?php return "{$x[0]}";"#,br#"<?php return "$x[$key]";"#,br#"<?php return "$x->a";"#,br#"<?php return "$x?->a";"#,br#"<?php return "$GLOBALS[0]";"#,br#"<?php return "{$_GET}";"#,br#"<?php function f($a="$x"){}"#,br#"<?php return "\u{}";"#,br#"<?php return "\u{110000}";"#,br#"<?php return "\u{ZZ}";"#,br#"<?php return "\400";"#,br#"<?php return "abc;"#,b"<?php return \"$\xc3\xa9\";"] {
        assert!(compile(src,DEFAULT_LIMITS).is_err(),"source {src:?}");
    }
}

#[test]
fn interpolated_offsets_preserve_key_spelling() {
    bytes(
        br#"<?php $a=["0"=>1,"-0"=>2,"1"=>3,"-1"=>4,"0x0"=>5,"-0x0"=>6,"00"=>7,"-00"=>8,
            "9223372036854775808"=>9,"-9223372036854775808"=>10,"2147483648"=>11,"-2147483648"=>12,
            "9223372036854775807"=>13,"-9223372036854775809"=>14,"name"=>15];
            return "$a[0]|$a[-0]|$a[1]|$a[-1]|$a[0x0]|$a[-0x0]|$a[00]|$a[-00]|$a[9223372036854775808]|$a[-9223372036854775808]|$a[2147483648]|$a[-2147483648]|$a[9223372036854775807]|$a[-9223372036854775809]|$a[name]";"#,
        b"1|2|3|4|5|6|7|8|9|10|11|12|13|14|15",
        b"",
    );
}

#[test]
fn interpolated_offsets_keep_byte_reads_and_array_copies() {
    bytes(
        br#"<?php $a=["A\0\xff"]; $copy=$a; $s="abcde";
            $first="<\$a[0]|$a[0]|$s[-3]>";
            $a[0]="changed"; echo "$copy[0]";
            return "$first|$a[0]|$copy[0]";"#,
        b"<$a[0]|A\0\xff|c>|changed|A\0\xff",
        b"A\0\xff",
    );
}

#[test]
fn simple_interpolation_preserves_bytes_and_scalar_conversions() {
    bytes(
        br#"<?php $name="x\0\xff";$yes=true;$no=false;$none=null;$n=-37;$fraction=1.5;
            return "[$name]|{$name}Z|\$name|\\$n|$yes,$no,$none|$fraction";"#,
        b"[x\0\xff]|x\0\xffZ|$name|\\-37|1,,|1.5",
        b"",
    );
}

#[test]
fn interpolation_has_one_result_and_preserves_copy_on_write() {
    bytes(
        br#"<?php $a="value";$b="{$a}";$c="<$a>";$a[0]="V";$b.="!";echo $a,$b; return "$c : $b";"#,
        b"<value> : value!",
        b"Valuevalue!",
    );
}

#[test]
fn interpolation_uses_bound_reference_values_each_iteration() {
    bytes(
        br#"<?php $array=[1,2,3];foreach($array as &$item){echo "[$item]";$item++;}unset($item);return "ok";"#,
        b"ok",
        b"[1][2][3]",
    );
}

#[test]
fn interpolation_limits_and_unsupported_operand_fail_before_output() {
    use php_rust_engine::execution::Error;
    for mode in MODES {
        let mut limits = DEFAULT_LIMITS;
        limits.string_bytes = 4;
        let p = compile(br#"<?php $x="12";$y="34";return "$x$y";"#, limits).unwrap();
        let (value, _) = p.run_with_array_mode(limits, OUTPUT_LIMIT, mode).unwrap();
        let Value::Bytes(value) = value else { panic!("expected bytes"); };
        assert_eq!(value.as_bytes(), b"1234");
        let p = compile(br#"<?php $x="12";$y="34";echo "=$x$y";"#, limits).unwrap();
        assert!(p.run_with_array_mode(limits, OUTPUT_LIMIT, mode).is_err());
        let p = compile(br#"<?php $array=[];echo "prefix $array suffix";"#, DEFAULT_LIMITS).unwrap();
        assert_eq!(p.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap_err(), Error::UnsupportedOperands);
    }
    let too_many = format!("<?php $x=1; return \"{}\";", "$x".repeat(33));
    assert!(compile(too_many.as_bytes(), DEFAULT_LIMITS).is_err());
}
