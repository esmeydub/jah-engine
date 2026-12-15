#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::{ArrayMode, Error},
};
const MODES: [ArrayMode; 2] = [ArrayMode::Contiguous, ArrayMode::Segmented];
fn check(source: &[u8], expected: &[u8]) {
    let program = compile(source, DEFAULT_LIMITS).unwrap();
    for mode in MODES {
        let (_, actual) = program.run_with_array_mode(DEFAULT_LIMITS, OUTPUT_LIMIT, mode).unwrap();
        assert_eq!(actual, expected, "{mode:?}");
    }
}
macro_rules! fixture {
    ($name:ident) => {
        #[test] fn $name() {
            check(include_bytes!(concat!("../fixtures/r29/", stringify!($name), ".php")),
                  include_bytes!(concat!("../fixtures/r29/", stringify!($name), ".expected")));
        }
    };
}
fixture!(if_arms);
fixture!(nested_if);
fixture!(dangling_else);
fixture!(while_control);
fixture!(for_order);
fixture!(foreach_value);
fixture!(foreach_reference);
fixture!(foreach_mixed);
fixture!(destructure);
fixture!(switch_cases);
fixture!(switch_lazy);
fixture!(multi_levels);
fixture!(finally);
fixture!(function_return);
fixture!(namespace_scope);
fixture!(html_template);
fixture!(switch_template);
fixture!(empty_and_case);
fixture!(source_lines);

#[test]
fn mixed_and_malformed_syntax_is_rejected() {
    for source in [
        "<?php if(true): echo 1; }",
        "<?php if(true) {echo 1; } endif;",
        "<?php if(false) echo 1; elseif(true): echo 2; endif;",
        "<?php if(false): echo 1; elseif(true) echo 2; endif;",
        "<?php if(false): echo 1; else if(true): echo 2; endif; endif;",
        "<?php if(false): else: else: endif;",
        "<?php if(true): echo 1; endif",
        "<?php if(true): if(false) echo 1; elseif(true): echo 2; endif;",
        "<?php while(false): endfor;",
        "<?php for(;;): endwhile;",
        "<?php foreach([1] as $v): }",
        "<?php switch(1): ;; case 1: break; endswitch;",
        "<?php switch(1): default: default: endswitch;",
        "<?php switch(1): ?>invalid<?php case 1: break; endswitch;",
        "<?php do: echo 1; while(false);",
        "<?php endwhile;",
    ] { assert!(compile(source.as_bytes(), DEFAULT_LIMITS).is_err(), "{source}"); }
}

#[test]
fn file_scope_imports_and_declarations_are_not_smuggled_through_alternative_bodies() {
    for source in [
        "<?php namespace A; if(true): ; use B as C; endif;",
        "<?php namespace A; while(false): ; use B as C; endwhile;",
        "<?php namespace A; for(;;): ; use B as C; endfor;",
        "<?php namespace A; foreach([] as $v): ; use B as C; endforeach;",
        "<?php namespace A; switch(1): case 1: ; use B as C; endswitch;",
        "<?php namespace A; if(true): ; namespace B; endif;",
        "<?php namespace A {if(true): } endif;",
        "<?php if(false): function f(){return 1;} endif;",
        "<?php if(false): class C{} endif;",
    ] { assert!(compile(source.as_bytes(), DEFAULT_LIMITS).is_err(), "{source}"); }
    check(b"<?php namespace A {function f(){return 3;}} namespace B {if(true): echo 1; endif; use function A\\f as g;echo g();}",b"13");
}

#[test]
fn ownership_verifier_still_rejects_closed_reference_domain_violations() {
    for source in [
        "<?php $a=[1];foreach($a as &$v): $a[]=2; endforeach;",
        "<?php $a=[1];foreach($a as &$a): endforeach;",
        "<?php $a=[1];foreach($a as &$v): foreach($a as &$w): endforeach; endforeach;",
        "<?php $a=[1];if(false): foreach($a as &$v): unset($a); endforeach; endif;",
    ] { assert!(compile(source.as_bytes(), DEFAULT_LIMITS).is_err(), "{source}"); }
}

#[test]
fn depth_instruction_and_fuel_budgets_are_shared() {
    let src=format!("<?php {}{}", "if(true):".repeat(60),"endif;".repeat(60));
    assert!(compile(src.as_bytes(), DEFAULT_LIMITS).is_err());
    let scoped=format!("<?php namespace A; {}{}", "if(true):".repeat(60),"endif;".repeat(60));
    assert!(compile(scoped.as_bytes(), DEFAULT_LIMITS).is_err());
    let mut limits=DEFAULT_LIMITS;
    limits.instructions=4;
    assert!(compile(b"<?php if(true): echo 1; else: echo 2; endif;",limits).is_err());
    limits=DEFAULT_LIMITS;limits.steps=25;
    let p=compile(b"<?php while(true): endwhile;",limits).unwrap();
    for mode in MODES {
        assert_eq!(p.run_with_array_mode(limits,OUTPUT_LIMIT,mode).unwrap_err(),Error::StepLimit);
    }
}

#[test]
fn equivalent_braced_and_alternative_bodies_share_ir_and_fuel() {
    let ordinary=b"<?php $a=0;for($i=0;$i<4;$i++){if($i===1){continue;}else{$a+=$i;}}echo $a;";
    let alternative=b"<?php $a=0;for($i=0;$i<4;$i++):if($i===1):continue;else:$a+=$i;endif;endfor;echo $a;";
    let left=compile(ordinary,DEFAULT_LIMITS).unwrap();
    let right=compile(alternative,DEFAULT_LIMITS).unwrap();
    assert_eq!(left.slots(),right.slots());
    assert_eq!(format!("{:?}",left.instructions()),format!("{:?}",right.instructions()));
    for mode in MODES {
        let (_,a)=left.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();
        let (_,b)=right.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();
        assert_eq!(a,b"5");assert_eq!(b,a);
        for steps in [1, 10, 30, 100, 300] {
            let mut limits=DEFAULT_LIMITS;limits.steps=steps;
            let a=left.run_capturing_output(limits,OUTPUT_LIMIT,mode);
            let b=right.run_capturing_output(limits,OUTPUT_LIMIT,mode);
            assert_eq!(a.result.as_ref().err(),b.result.as_ref().err());
            assert_eq!(a.output,b.output);
        }
    }
}
