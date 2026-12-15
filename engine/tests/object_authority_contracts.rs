#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT}, execution::{ArrayMode, Error}};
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
            check(include_bytes!(concat!("../fixtures/r31/", stringify!($name), ".php")),
                  include_bytes!(concat!("../fixtures/r31/", stringify!($name), ".expected")));
        }
    };
}
fixture!(abstract_base);
fixture!(abstract_partial);
fixture!(dump);
fixture!(final_inherited);
fixture!(instantiation_faults);
fixture!(interface_static);
fixture!(interface_transitive);
fixture!(interfaces);
fixture!(namespace_interfaces);
fixture!(nested_recursion);
fixture!(path_visibility);
fixture!(private_alias_denied);
fixture!(private_constructor);
fixture!(private_methods);
fixture!(protected_dispatch);
fixture!(quiet_visibility);
fixture!(return_interface);
fixture!(static_private);
fixture!(typed_compare);
fixture!(typed_defaults);
fixture!(typed_error_atomic);
fixture!(typed_inheritance);
fixture!(typed_init);
fixture!(typed_operators);
fixture!(typed_scope);
fixture!(visibility_fields);

#[test]
fn rejects_invalid_declaration_graphs() {
    for source in [
        "interface I {function f();} class A implements I{}",
        "interface I {function f();} class A implements I{protected function f(){}}",
        "interface I {function f(int $x):int;} class A implements I{function f(string $x):int{return 1;}}",
        "interface I{function f();} interface J{function f(int $n);} interface K extends I,J{}",
        "interface I{function f(){}}",
        "interface I{private function f();}",
        "interface I{public $x=1;}",
        "class A{} class B implements A{}",
        "class A implements Missing{}",
        "interface I{} class A implements I,I{}",
        "final class A{} class B extends A{}",
        "class A{final function f(){}} class B extends A{function f(){}}",
        "abstract class A{abstract private function f();}",
        "abstract class A{abstract function f();} class B extends A{}",
        "class A{abstract function f();}",
        "class A{public function f(){}} class B extends A{protected function f(){}}",
    ] { assert!(compile(format!("<?php {source}").as_bytes(), DEFAULT_LIMITS).is_err(), "{source}"); }
}
#[test]
fn rejects_unverified_property_contracts_and_shadowing() {
    for source in [
        "class A{public int $x='bad';}",
        "class A{public int $x=null;}",
        "class A{public float $x='2';}",
        "class A{private public $x=1;}",
        "class A{private $x=1;} class B extends A{public $x=2;}",
        "class A{public int $x=1;} class B extends A{public string $x='x';}",
        "class A{public $x=1;} class B extends A{protected $x=2;}",
        "class A{public static int $x=1;}",
        "class A{public readonly int $x;}",
        "class A{public array $x=[];}",
    ] { assert!(compile(format!("<?php {source}").as_bytes(), DEFAULT_LIMITS).is_err(), "{source}"); }
}
#[test]
fn typed_reference_and_path_boundaries_are_terminal_before_mutation() {
    for source in [
        "<?php class A{public int $x=1;} $a=new A;echo $a->x;$r=&$a->x;echo 'unreachable';",
        "<?php class A{public int $x=1;} $a=new A;echo $a->x;$v=2;$a->x=&$v;echo 'unreachable';",
        "<?php class A{public string $x='1';} $a=new A;echo $a->x;$a->x[0]='2';echo 'unreachable';",
        "<?php class A{private $x=1;}class B extends A{}$b=new B;echo 1;$b->x=2;echo 'unreachable';",
    ] {
        let p=compile(source.as_bytes(),DEFAULT_LIMITS).unwrap();
        for mode in MODES {
            let r=p.run_capturing_output(DEFAULT_LIMITS,OUTPUT_LIMIT,mode);
            assert!(matches!(r.result,Err(Error::UnsupportedOperands)),"{source}: {:?}",r.result);
            assert_eq!(r.output,b"1");
        }
    }
}
#[test]
fn nonpublic_static_access_is_catchable_and_computed_calls_remain_closed() {
    check(b"<?php class A{private static function f(){return 1;}}try{A::f();}catch(Error $e){echo $e->getMessage();}",
        b"Call to private method A::f() from global scope");
    let source=b"<?php class A{protected static function f(){return 1;}}$m='f';echo A::$m();";
    assert!(compile(source,DEFAULT_LIMITS).is_err());
}
