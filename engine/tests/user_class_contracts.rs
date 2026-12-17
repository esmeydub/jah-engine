#![forbid(unsafe_code)]
use php_rust_engine::{compiler::{compile,DEFAULT_LIMITS,OUTPUT_LIMIT},execution::{ArrayMode,Error},HeapError,Value};
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
fn good(s:&str,want:&[u8]){let source=format!("<?php {s}");let program=compile(source.as_bytes(),DEFAULT_LIMITS).unwrap();for mode in MODES{let(v,out)=program.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap();assert!(matches!(v,Value::Int(1)));assert_eq!(out,want);}}
fn negative(s:&str){let source=format!("<?php {s}");assert!(compile(source.as_bytes(),DEFAULT_LIMITS).is_err(),"{s}");}
fn runtime(s:&str,want:Error){let source=format!("<?php {s}");let program=compile(source.as_bytes(),DEFAULT_LIMITS).unwrap();for mode in MODES{assert_eq!(program.run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode).unwrap_err(),want);}}
#[test]fn a_empty_identity(){good(r###"class C01Empty{} $a=new C01Empty();$b=new C01Empty;$c=$a;echo (int)($a==$b),":",(int)($a===$b),":",(int)($a===$c);"###,b"1:0:1");}
#[test]fn a_defaults(){good(r###"class C01Box{public $x=7,$X=9;public $y;public $s="a\0\xFF";public $f=-1.5;public $flag=true;}$a=new C01Box();echo $a->x,":",$a->X,":",(int)($a->y===null),":",$a->s,":",$a->f,":",$a->flag;"###,b"7:9:1:a\x00\xff:-1.5:1");}
#[test]fn a_forward_case(){good(r###"$a=new c01BOX;class C01Box{public $v=6;}echo $a->v;"###,b"6");}
#[test]fn a_copy_identity(){good(r###"class C01Box{public $v=1;}$a=new C01Box;$b=$a;$c=new C01Box;$b->v=8;echo $a->v,":",$c->v,":",(int)($a===$b);"###,b"8:1:1");}
#[test]fn a_bytes_independent(){good(r###"class C01Box{public $s="abc";}$a=new C01Box;$b=new C01Box;$a->s[0]="X";echo $a->s,":",$b->s;"###,b"Xbc:abc");}
#[test]fn a_alias_default(){good(r###"class C01Box{public $x=1;}$a=new C01Box;$b=new C01Box;$r=&$a->x;$r=9;echo $a->x,":",$b->x,":";unset($r);$a->x=3;echo $a->x;"###,b"9:1:3");}
#[test]fn a_bind_property(){good(r###"class C01Box{public $x;}$a=new C01Box;$r=4;$a->x=&$r;$r=8;echo $a->x,":";$a->x=7;echo $r;"###,b"8:7");}
#[test]fn a_quiet(){good(r###"class C01Box{public $x;public $y=0;public $z=3;}$a=new C01Box;echo (int)isset($a->x),":",(int)empty($a->y),":",(int)isset($a->z),":",(int)isset($a->missing),":",(int)empty($a->missing),":",$a->x??9;"###,b"0:1:1:0:1:9");}
#[test]fn a_distinct_classes(){good(r###"class C01Box{public $x=1;}class C01Other{public $x=1;}$a=new C01Box;$b=new C01Other;echo (int)($a==$b),":",(int)($a!=$b),":",(int)($a===$b),":",(int)($a<$b),":",(int)($a>$b),":",$a<=>$b,":",$b<=>$a;"###,b"0:1:0:0:0:1:1");}
#[test]fn a_stdclass_control(){good(r###"class C01Box{public $x=1;}$a=new C01Box;$b=new stdClass();$b->x=1;$b->extra=3;echo (int)($a==$b),":",$b->extra;unset($b->extra);echo ":",(int)isset($b->extra);"###,b"0:3:0");}
#[test]fn a_loose_fields(){good(r###"class C01Box{public $x=1;public $y=2;}$a=new C01Box;$b=new C01Box;$b->x="1";echo (int)($a==$b),":",(int)($a===$b),":";$b->y=8;echo (int)($a!=$b);"###,b"1:0:1");}
#[test]fn a_array_compare(){good(r###"class C01Box{public $x=1;}class C01Other{public $x=1;}$a=new C01Box;$b=new C01Box;$c=new C01Other;echo (int)([$a]==[$b]),":",(int)([$a]==[$c]),":",(int)([$a]===[$a]);"###,b"1:0:1");}
#[test]fn a_function_namespace(){good(r###"function C01Box(){return 5;}class C01Box{public $v=6;}$a=new C01Box();echo C01Box(),":",$a->v;"###,b"5:6");}
#[test]fn a_return_object(){good(r###"class C01Box{public $v=2;}function make_box($v){$a=new C01Box;$a->v=$v;return $a;}function change_box($o){$o->v=8;return $o;}$a=make_box(4);$b=change_box($a);echo $a->v,":",(int)($a===$b);"###,b"8:1");}
#[test]fn a_ref_parameter(){good(r###"class C01Box{public $v=1;}function replace_box(&$x){$x=new C01Box;$x->v=8;}$a=new C01Box;$b=$a;replace_box($a);echo $a->v,":",$b->v;"###,b"8:1");}
#[test]fn a_gc_cycle(){good(r###"class C01Box{public $v=4;public $next;}$a=new C01Box;$a->next=$a;for($i=0;$i<5000;$i++){$t=new C01Box;}echo $a->next->v,":",(int)($a==$a);"###,b"4:1");}
#[test]fn a_gc_nested_edges(){good(r###"class C01Box{public $v=3;public $next;}$a=new C01Box;$b=new C01Box;$a->next=[$b];unset($b);for($i=0;$i<5000;$i++){$t=new C01Box;}$x=$a->next[0];echo $x->v;"###,b"3");}
#[test]fn a_property_expression(){good(r###"class C01Box{public $v=3;}$a=new C01Box;$old=$a->v++;$a->v+=4;echo $old,":",$a->v;"###,b"3:8");}
#[test]fn a_name_case(){good(r###"class C01Box{public $x=1;public $X=2;}$a=new C01BOX;echo $a->x,":",$a->X,":",(int)isset($a->XX);"###,b"1:2:0");}
#[test]fn a_null_coalesce(){good(r###"class C01Box{public $x;}$a=new C01Box;$a->x??=8;echo $a->x,":";$a->x??=9;echo $a->x;"###,b"8:8");}
#[test]fn b_basic_method(){good(r###"class C01Box{public $v=2;public function add($n){$this->v+=$n;return $this->v;}}$a=new C01Box;$b=$a;echo $a->ADD(5),":",$b->v;"###,b"7:7");}
#[test]fn b_void_statement(){good(r###"class C01Box{public $v=1;public function setv($n){$this->v=$n;}}$a=new C01Box;$a->setv(8);echo $a->v,":",(int)($a->setv(9)===null),":",$a->v;"###,b"8:1:9");}
#[test]fn b_early_return(){good(r###"class C01Box{public $v=3;public function choose($n){if($n){return $this->v;}return 9;}}$a=new C01Box;echo $a->choose(1),":",$a->choose(0);"###,b"3:9");}
#[test]fn b_multiple_instances(){good(r###"class C01Box{public $v=1;public function bump(){$this->v++;return $this->v;}}$a=new C01Box;$b=new C01Box;echo $a->bump(),":",$a->bump(),":",$b->bump();"###,b"2:3:2");}
#[test]fn b_namespace(){good(r###"function same(){return 5;}class C01Box{public function same(){return 8;}}$a=new C01Box;echo same(),":",$a->same();"###,b"5:8");}
#[test]fn b_helper_recursion(){good(r###"function twice($n){if($n<=0){return 0;}return 2+twice($n-1);}class C01Box{public $v=1;public function calc($n){return $this->v+twice($n);}}$a=new C01Box;echo $a->calc(5);"###,b"11");}
#[test]fn b_gc_saved_frame(){good(r###"function churn_box(){for($i=0;$i<5000;$i++){$x=new stdClass();}return 2;}class C01Box{public $v=7;public function callhelper(){$n=churn_box();return $this->v+$n;}}echo (new C01Box())->callhelper();"###,b"9");}
#[test]fn b_receiver_snapshot(){good(r###"class C01Box{public $v=1;public function add($n){$this->v+=$n;return $this->v;}}function swap_box(&$x){$x=new C01Box;$x->v=99;return 2;}$a=new C01Box;$old=$a;echo $a->add(swap_box($a)),":",$old->v,":",$a->v;"###,b"3:3:99");}
#[test]fn b_argument_order(){good(r###"class C01Box{public function combine($a,$b){return $a*10+$b;}}$a=new C01Box;$i=1;echo $a->combine($i++,$i++),":",$i;"###,b"12:3");}
#[test]fn b_distinct_static_targets(){good(r###"class C01Box{public function one(){return 1;}}class C01Other{public function two(){return 2;}}$a=new C01Box;$b=new C01Other;echo $a->one(),":",$b->two();"###,b"1:2");}
#[test]fn b_property_alias(){good(r###"class C01Box{public $v=1;public function bump($n){$this->v+=$n;return $this->v;}}$a=new C01Box;$r=&$a->v;echo $a->bump(3),":",$r;"###,b"4:4");}
#[test]fn b_binary_return(){good(r###"class C01Box{public $s="\0\xFF";public function bytes(){return $this->s;}}$a=new C01Box;echo $a->bytes();"###,b"\x00\xff");}
#[test]fn b_quiet(){good(r###"class C01Box{public $v;public function hasv(){return isset($this->v);}}$a=new C01Box;echo (int)($a->hasv()),":";$a->v=8;echo (int)($a->hasv());"###,b"0:1");}
#[test]fn b_forward_method(){good(r###"$a=new C01Box;echo $a->value();class C01Box{public function value(){return 9;}}"###,b"9");}
#[test]
fn static_methods_are_receiverless_and_preserve_named_argument_order() {
    good(
        r###"
        $i = 1;
        echo Blend::make(second: $i++, first: $i++), "|";
        $obj = new Blend;
        echo $obj->local(), "|";
        $source = [4, 5];
        $copy = BLEND::updated($source);
        echo $source[0], "|", $copy[0], "|", $i;
        class Blend {
            static public function make($first, $second) { return $first * 10 + $second; }
            function local() { return 3; }
            public static function updated($array) { $array[0] = 9; return $array; }
        }
        "###,
        b"21|3|4|9|3",
    );
}

#[test]
fn static_methods_enforce_the_closed_call_contract() {
    // R56 adds per-request local statics. Validate declaration and reuse.
    good("function f() { static $a = 1; }", b"");
    good("function f() { static $a = 1; echo $a++; } f(); f();", b"12");
    for source in [
        "class X { static function __construct() {} }",
        "class X { static function f() { return $this; } }",
        "class X { static function f($a) {} } X::f();",
        "class X { function f() {} } X::f();",
        "class X { static function f() {} } f();",
        "class X { static function f() {} function F() {} }",
        "class X { public static $a; }",
        "function f() { static $this; }",
    ] {
        negative(source);
    }
}

#[test]
fn static_magic_dispatch_preserves_name_arguments_and_direct_lookup() {
    good(
        r###"
        $i = 1;
        echo Magic::MiSs($i++, named: $i++), "|", $i, "|";
        echo Magic::LOCAL(4), "|", Magic::NoArgs(), "|";
        echo Magic::__CALLSTATIC("direct", [7, "named" => 8]);
        class Magic {
            static public function __callStatic($method, $args) {
                if (count($args) === 0) { return $method; }
                return $method . "=" . $args[0] . "," . $args["named"];
            }
            public static function local($value) { return $value + 10; }
        }
        "###,
        b"MiSs=1,2|3|14|NoArgs|direct=7,8",
    );
}

#[test]
fn static_magic_validates_hook_and_does_not_override_invalid_direct_calls() {
    for source in [
        "class X { function __callStatic($name, $args) {} }",
        "class X { static function __callStatic($name) {} }",
        "class X { static function __callStatic($name, $args, $extra) {} }",
        "class X { static function __callStatic(&$name, $args) {} }",
        "class X { static function __callStatic($name, $args = []) {} }",
        "class X { static function __callStatic($name, ...$args) {} }",
        "class X { static function __callStatic($n, $a) {} function f() {} } X::f();",
        "class X { static function __callStatic($n, $a) {} } X::f(x: 1, x: 2);",
        "class X { static function __callStatic($n, $a) {} } X::f(x: 1, 2);",
    ] {
        negative(source);
    }
    let duplicate = b"<?php class X { static function __callStatic($n, $a) {} static function __CALLSTATIC($n, $a) {} }";
    let result = compile(duplicate, DEFAULT_LIMITS);
    assert!(matches!(result, Err(error) if error.message == "duplicate method name"));
}

#[test]
fn static_magic_keeps_array_arguments_alive_across_collection_and_unwinding() {
    good(
        r###"
        function allocate() {
            for ($i = 0; $i < 5000; ++$i) { new Exception("temporary"); }
            return 9;
        }
        function stop() { throw new Exception("caught"); }
        class Magic {
            public static function __callStatic($method, $args) {
                $args[0][0] = $args["write"];
                return $args[0];
            }
        }
        $original = [1, 2];
        try { Magic::Skip([4], write: stop()); }
        catch (Exception $e) { echo $e->getMessage(), "|"; }
        $changed = Magic::Apply($original, write: allocate());
        echo $original[0], "|", $changed[0];
        "###,
        b"caught|1|9",
    );
}

#[test]
fn static_constructor_fault_precedes_arguments_and_magic_dispatch() {
    good(
        r###"
        function side() { echo "argument"; return 5; }
        class Without {
            public static function __callStatic($method, $args) { echo "magic"; }
        }
        try { Without::__construct(value: side()); }
        catch (Error $e) { echo $e->getMessage(); }
        finally { echo "|finally"; }
        if (false) { Without::__construct(side()); }
        echo "|done";
        "###,
        b"Cannot call constructor|finally|done",
    );
}

#[test]
fn static_constructor_fault_preserves_declared_name_and_allows_instantiation() {
    good(
        r###"
        class MixedCase {
            public $value;
            public function __CoNStRuCt($value) { $this->value = $value; }
        }
        try { MIXEDCASE::__CONSTRUCT(1); }
        catch (Error $e) { echo $e->getMessage(), "|"; }
        $obj = new mixedcase(9);
        echo $obj->value;
        "###,
        b"Non-static method MixedCase::__CoNStRuCt() cannot be called statically|9",
    );
}

#[test]
fn static_constructor_fault_uses_implicit_error_and_keeps_scoped_calls_closed() {
    runtime(
        "class A {} A::__construct();",
        Error::UncaughtThrown(php_rust_engine::execution::ThrowableClass::Error),
    );
    negative("class A { public function __construct() {} public function again() { A::__construct(); } }");
}

#[test]
fn dynamic_static_calls_snapshot_name_and_select_declared_or_magic_method() {
    good(r###"
        class Target {
            static function Known($name, $next) { return $name . $next; }
            static function Other($x) { return $x + 1; }
            static function __callStatic($name, $args) {
                return $name . ":" . count($args);
            }
        }
        $name = "kNoWn";
        echo Target::$name($name = "Other", "!"), "|";
        echo Target::$name(4), "|";
        $path = ["Other"];
        echo Target::{$path[0]}(8), "|";
        $name = "Other\0ignored";
        echo Target::$name(4), "|";
        $name = "__construct";
        echo Target::$name();
        "###,
        b"Other!|5|9|Other:1|__construct:0",
    );
}

#[test]
fn dynamic_static_lookup_errors_precede_argument_evaluation() {
    good(r###"
        function unexpected() { echo "argument"; return 0; }
        class Declared { function instance($value) {} }
        $name = 4;
        try { Declared::$name(unexpected()); }
        catch (Error $error) { echo $error->getMessage(), "|"; }
        $name = "Instance";
        try { Declared::$name(unexpected()); }
        catch (Error $error) { echo $error->getMessage(), "|"; }
        $name = "Gone";
        try { Declared::$name(unexpected()); }
        catch (Error $error) { echo $error->getMessage(); }
        "###,
        b"Method name must be a string|Non-static method Declared::instance() cannot be called statically|Call to undefined method Declared::Gone()",
    );
}

#[test]
fn dynamic_static_dispatch_keeps_closed_arity_and_argument_domain() {
    runtime("class A { static function f($arg) {} } $name = 'f'; A::$name();", Error::ArgumentCount);
    runtime("class A { static function f($arg) {} } $name = 'f'; A::$name(1, 2);", Error::ArgumentCount);
    negative("class A { static function f($arg) {} } $name = 'f'; A::$name(arg: 1);");
    negative("class A { static function f() {} } A::{'f'}();");
}

#[test]fn reject_duplicate_class(){negative(r###"class C01Box{}class c01BOX{}"###);}
#[test]fn reject_stdclass_collision(){negative(r###"class STDClass{}"###);}
#[test]fn reject_reserved_class(){negative(r###"class string{}"###);}
#[test]fn reject_duplicate_property(){negative(r###"class C01Box{public $x;public $x=1;}"###);}
#[test]
fn constructor_independent() {
    good(r###"class C01Box{public $x=0;public function __construct($n){$this->x=$n;}}$a=new C01Box(7);$b=new C01Box(12);echo $a->x,":",$b->x;"###, b"7:12");
}

#[test]
fn constructor_order_and_ignored_return() {
    good(r###"function arg($n){echo $n;return $n;}class C01Box{public $x;public function __CoNsTrUcT($a,$b){echo "C";$this->x=$a+$b;return 77;}}$a=new C01Box(arg(1),arg(2));echo ":",$a->x;"###, b"12C:3");
}

#[test]
fn constructor_gc_in_argument_and_body() {
    good(r###"function churn(){for($i=0;$i<5000;$i++){$t=new stdClass();}return 2;}class C01Box{public $v=1;public function __construct($x){$this->v+=$x;$this->v+=churn();}}$a=new C01Box(churn());$alias=&$a->v;echo $a->v,":",$alias;"###, b"5:5");
}

#[test]
fn constructor_optional_parentheses_and_early_return() {
    good(r###"$a=new C01Box;echo $a->x;class C01Box{public $x=1;public function __construct(){$this->x=3;return;$this->x=9;}}"###, b"3");
}

#[test]
fn constructor_rejects_unsupported_calls() {
    negative(r###"class C01Box{public function __construct($x){}}$a=new C01Box;"###);
    negative(r###"class C01Box{public function __construct(){}}$a=new C01Box();$a->__construct();"###);
    good(r###"class C01Box{public function __construct($x){}}$a=new C01Box([1]);"###,b"");
}

#[test]fn destructor_signature(){good("class C01Box{public function __destruct(){}}",b"");negative("class C01Box{public function __destruct($arg){}}");}
#[test]fn reject_magic(){negative(r###"class C01Box{public function __get($n){return 1;}}"###);}
#[test]fn reject_unknown_parent(){negative(r###"class C01Other extends C01Missing{}"###);}
#[test]fn reject_trait(){negative(r###"trait C01Box{}"###);}
#[test]fn reject_interface(){negative(r###"interface C01Box{public function f(){}}"###);}
#[test]fn empty_enum(){good("enum C01Box{}",b"");negative("enum C01Box{case A;case A;}");}
#[test]fn reject_conditional(){negative(r###"if(false){class C01Box{}}"###);}
#[test]fn reject_nested_class(){negative(r###"function make_box(){class C01Box{}}"###);}
#[test]fn reject_private(){negative(r###"class C01Box{private public $x=1;}"###);}
#[test]fn reject_typed(){negative(r###"class C01Box{public int $x='invalid';}"###);}
#[test]fn reject_static(){negative(r###"class C01Box{public static $x=1;}"###);}
#[test]fn reject_readonly(){negative(r###"class C01Box{public readonly $x;}"###);}
#[test]fn reject_property_array_default(){negative(r###"class C01Box{public $x=[1];}"###);}
#[test]fn reject_property_this(){negative(r###"class C01Box{public $this;}"###);}
#[test]fn reject_unknown_class(){negative(r###"if(false){$a=new C01Missing;}"###);}
#[test]fn reject_ctor_args(){negative(r###"class C01Box{}$a=new C01Box(1);"###);}
#[test]fn reject_dynamic_new(){negative(r###"class C01Box{}$x="C01Box";$a=new $x;"###);}
#[test]fn reject_dynamic_method(){negative(r###"class C01Box{public function f(){return 1;}}$a=new C01Box;$m="f";echo $a->$m();"###);}
#[test]fn reject_unknown_method(){negative(r###"class C01Box{}$a=new C01Box;echo $a->missing();"###);}
#[test]fn reject_method_duplicate(){negative(r###"class C01Box{public function f(){}public function F(){}}"###);}
#[test]
fn identical_method_name_uses_receiver_class_at_the_same_site() {
    good(r###"class C01Box{public function f(){return 1;}}class C01Other{public function F(){return 2;}}function call_box($x){return $x->F();}$a=new C01Box;$b=new C01Other;echo call_box($a),call_box($b);"###, b"12");
}

#[test]
fn shared_name_uses_each_method_signature() {
    good(r###"class C01Box{public function f($x){return $x+1;}}class C01Other{public function F($x,$y){return $x+$y;}}$a=new C01Box;$b=new C01Other;echo $a->F(2),":",$b->f(3,4);"###, b"3:7");
    runtime(r###"class C01Box{public function f($x){return $x;}}class C01Other{public function F($x,$y){return $x+$y;}}$b=new C01Other;echo $b->f(1);"###, Error::ArgumentCount);
}

#[test]
fn shared_name_keeps_receiver_across_argument_effects_and_collection() {
    good(r###"class C01Box{public $v=1;public function f($x){$this->v+=$x;return $this->v;}}class C01Other{public $v=90;public function F($x){return 99;}}function swap_box(&$x){$x=new C01Other;for($i=0;$i<5000;$i++){$t=new stdClass();}return 2;}$a=new C01Box;$alias=&$a->v;echo $a->f(swap_box($a)),":",$alias,":",$a->v;"###, b"3:3:90");
}

#[test]fn reject_method_ref_param(){negative(r###"class C01Box{public function f(&$x){}}"###);}
#[test]fn method_default_fills_omitted_argument(){good(r###"class C01Box{public function f($x=1){return $x;}}$a=new C01Box;echo $a->f(),":",$a->f(7);"###,b"1:7");}
#[test]fn reject_method_variadic(){negative(r###"class C01Box{public function f(...$x){}}"###);}
#[test]fn known_method_named_arg_keeps_default(){good(r###"class C01Box{public function f($x=1,$y=3){return $x*10+$y;}}$a=new C01Box;echo $a->f(y:2);"###,b"12");}
#[test]fn reject_method_wrong_arity(){negative(r###"class C01Box{public function f($x){return $x;}}$a=new C01Box;echo $a->f();"###);}
#[test]fn reject_this_outside(){negative(r###"$this=1;"###);}
#[test]fn reject_this_parameter(){negative(r###"function f($this){}"###);}
#[test]fn reject_this_reassign(){negative(r###"class C01Box{public function f(){if(false){$this=1;}}}"###);}
#[test]fn reject_this_unset(){negative(r###"class C01Box{public function f(){unset($this);}}"###);}
#[test]fn reject_this_alias(){negative(r###"class C01Box{public function f(){$r=&$this;}}"###);}
#[test]fn method_receiver_identity(){good("class C01Box{public function f(){return $this;}}$o=new C01Box;echo (int)($o->f()===$o);",b"1");}
#[test]fn reject_method_missing_property(){negative(r###"class C01Box{public function f(){if(false){return $this->missing;}}}"###);}
#[test]fn method_nested_call(){good(r###"class C01Box{public function f(){return 1;}public function g(){$x=new C01Box;return $x->f();}}$o=new C01Box;echo $o->g();"###,b"1");}
#[test]fn method_array_local(){good("class C01Box{public function f(){$a=[1];return $a;}}$o=new C01Box;$a=$o->f();echo $a[0];",b"1");}
#[test]fn reject_method_ref_helper(){negative(r###"function helper(&$v){return 1;}class C01Box{public function f($v){return helper($v);}}"###);}
#[test]fn reject_element_domain(){negative(r###"class C01Box{}$a=[1];$r=&$a[0];$x=new C01Box;"###);}
#[test]fn reject_element_domain_unreachable(){negative(r###"class C01Box{}$a=[1];$r=&$a[0];if(false){$x=new C01Box;}"###);}
#[test]fn reject_foreach_closed(){negative(r###"class C01Box{}$a=[1];foreach($a as &$v){}"###);}
#[test]fn reject_name_too_long(){negative(r###"class AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA{}"###);}
#[test]fn reject_too_many_classes(){negative(r###"class C01C0{}class C01C1{}class C01C2{}class C01C3{}class C01C4{}class C01C5{}class C01C6{}class C01C7{}class C01C8{}class C01C9{}class C01C10{}class C01C11{}class C01C12{}class C01C13{}class C01C14{}class C01C15{}class C01C16{}class C01C17{}class C01C18{}class C01C19{}class C01C20{}class C01C21{}class C01C22{}class C01C23{}class C01C24{}class C01C25{}class C01C26{}class C01C27{}class C01C28{}class C01C29{}class C01C30{}class C01C31{}class C01C32{}class C01C33{}class C01C34{}class C01C35{}class C01C36{}class C01C37{}class C01C38{}class C01C39{}class C01C40{}class C01C41{}class C01C42{}class C01C43{}class C01C44{}class C01C45{}class C01C46{}class C01C47{}class C01C48{}class C01C49{}class C01C50{}class C01C51{}class C01C52{}class C01C53{}class C01C54{}class C01C55{}class C01C56{}class C01C57{}class C01C58{}class C01C59{}class C01C60{}class C01C61{}class C01C62{}class C01C63{}class C01C64{}"###);}
#[test]fn reject_too_many_properties(){negative(r###"class C01Box{public $p0;public $p1;public $p2;public $p3;public $p4;public $p5;public $p6;public $p7;public $p8;public $p9;public $p10;public $p11;public $p12;public $p13;public $p14;public $p15;public $p16;public $p17;public $p18;public $p19;public $p20;public $p21;public $p22;public $p23;public $p24;public $p25;public $p26;public $p27;public $p28;public $p29;public $p30;public $p31;public $p32;public $p33;public $p34;public $p35;public $p36;public $p37;public $p38;public $p39;public $p40;public $p41;public $p42;public $p43;public $p44;public $p45;public $p46;public $p47;public $p48;public $p49;public $p50;public $p51;public $p52;public $p53;public $p54;public $p55;public $p56;public $p57;public $p58;public $p59;public $p60;public $p61;public $p62;public $p63;public $p64;}"###);}
#[test]fn reject_too_many_methods(){negative(r###"class C01Box{public function m0(){}public function m1(){}public function m2(){}public function m3(){}public function m4(){}public function m5(){}public function m6(){}public function m7(){}public function m8(){}public function m9(){}public function m10(){}public function m11(){}public function m12(){}public function m13(){}public function m14(){}public function m15(){}public function m16(){}public function m17(){}public function m18(){}public function m19(){}public function m20(){}public function m21(){}public function m22(){}public function m23(){}public function m24(){}public function m25(){}public function m26(){}public function m27(){}public function m28(){}public function m29(){}public function m30(){}public function m31(){}public function m32(){}}"###);}
#[test]fn runtime_dynamic_property_write(){runtime(r###"class C01Box{}$a=new C01Box;$a->x=1;"###,Error::Heap(HeapError::WrongKind));}
#[test]fn runtime_dynamic_property_alias(){runtime(r###"class C01Box{}$a=new C01Box;$r=&$a->x;"###,Error::Heap(HeapError::WrongKind));}
#[test]fn runtime_declared_unset(){runtime(r###"class C01Box{public $x=1;}$a=new C01Box;unset($a->x);"###,Error::Heap(HeapError::WrongKind));}
#[test]fn runtime_missing_read(){runtime(r###"class C01Box{}$a=new C01Box;echo $a->x;"###,Error::MissingProperty);}
#[test]fn runtime_wrong_receiver(){runtime(r###"class C01Box{public function f(){return 1;}}class C01Other{}$a=new C01Other;echo $a->f();"###,Error::UnsupportedOperands);}
#[test]fn runtime_scalar_receiver(){runtime(r###"class C01Box{public function f(){return 1;}}$a=1;echo $a->f();"###,Error::UnsupportedOperands);}
#[test]fn runtime_std_receiver(){runtime(r###"class C01Box{public function f(){return 1;}}$a=new stdClass();echo $a->f();"###,Error::UnsupportedOperands);}
#[test]fn runtime_method_object_arg(){good(r###"class C01Box{public function f($v){return 1;}}$a=new C01Box;echo $a->f($a);"###,b"1");}
#[test]fn runtime_method_array_arg(){good(r###"class C01Box{public function f($v){return 1;}}$a=new C01Box;echo $a->f([1]);"###,b"1");}
#[test]fn runtime_method_object_field(){runtime(r###"class C01Box{public $x;public function f(){return $this->x;}}$a=new C01Box;$a->x=new C01Box;echo $a->f();"###,Error::UnsupportedOperands);}
#[test]fn runtime_method_helper_object_return(){runtime(r###"function help_box(){return new stdClass();}class C01Box{public function f(){return help_box();}}$a=new C01Box;echo $a->f();"###,Error::UnsupportedOperands);}
#[test]fn runtime_main_object_escape(){runtime(r###"class C01Box{}return new C01Box;"###,Error::UnsupportedValue);}
#[test]fn runtime_main_array_identity_escape(){runtime(r###"class C01Box{}return [new C01Box];"###,Error::UnsupportedValue);}
#[test]fn class_source_limits_exact(){
    let classes=(0..64).map(|i|format!("class C01C{i}{{}}")).collect::<Vec<_>>().join("");good(&format!("{classes}$a=new C01C63;echo 1;"),b"1");
    let props=(0..64).map(|i|format!("public $p{i};")).collect::<Vec<_>>().join("");good(&format!("class C01Box{{{props}}}$a=new C01Box;echo (int)($a->p63===null);"),b"1");
    let name="A".repeat(128);good(&format!("class {name}{{}}$a=new {name};echo 1;"),b"1");
    let methods=(0..32).map(|i|format!("public function m{i}(){{return {i};}}")).collect::<Vec<_>>().join("");good(&format!("class C01Box{{{methods}}}$a=new C01Box;echo $a->m31();"),b"31");
}
#[test]fn class_work_exact_through_frames(){
    let base=format!("class C01Big{{public $x=\"{}\";}}function build_box(){{$a=new C01Big;}}", "x".repeat(1024));
    let limit=(64*1024*1024)/1089;
    let body=|n|format!("{base}for($i=0;$i<{n};$i++){{build_box();}}echo $i;");
    good(&body(limit),limit.to_string().as_bytes());
    runtime(&body(limit+1),Error::Heap(HeapError::WorkLimit));
}

#[test]fn a_stdclass_equal_fields(){good(r###"class C01Box{public $x=1;}$a=new C01Box;$b=new stdClass();$b->x=1;echo (int)($a==$b),":",(int)($b==$a);"###,b"0:0");}
#[test]fn receiver_precheck_before_arguments(){runtime(r###"function bad_arg(){return 1/0;}class C01Box{public function f($x){return $x;}}class C01Other{}$a=new C01Other;echo $a->f(bad_arg());"###,Error::UnsupportedOperands);}

#[test]fn negative_new_no_parens_direct_property(){negative(r###"class C01Box{public $x=1;}echo new C01Box->x;"###);}

#[test]fn negative_new_no_parens_direct_method(){negative(r###"class C01Box{public function f(){return 1;}}echo new C01Box->f();"###);}

#[test]
fn constructor_reference_same_cell_and_value_snapshot() {
    good(r###"class C01Box{public $before;public function __construct($saved,&$a,&$b){$a=9;$b+=2;$this->before=$saved;}}$x=2;$o=new C01Box($x,$x,$x);echo $o->before,":",$x;"###, b"2:11");
}

#[test]
fn constructor_reference_property_kept_across_gc() {
    good(r###"function churn(){for($i=0;$i<5000;$i++){$t=new stdClass();}return 3;}class C01Box{public $v;public function __construct(&$x,$n){$x+=$n;$this->v=$x;}}$h=new stdClass();$h->v=2;$alias=&$h->v;$o=new C01Box($h->v,churn());echo $o->v,":",$h->v,":",$alias;"###, b"5:5:5");
}

#[test]
fn constructor_reference_undefined_initializes_as_null() {
    good(r###"class C01Box{public function __construct(&$v){if($v===null){$v=7;}}}$o=new C01Box($x);echo $x;"###, b"7");
}

#[test]
fn constructor_reference_rejects_unsupported_arguments() {
    negative(r###"class C01Box{public function __construct(&$x){}}$o=new C01Box(1);"###);
    negative(r###"class C01Box{public function __construct(&$x){}}$x=1;$o=new C01Box($x+1);"###);
    negative(r###"class C01Box{public function __construct(&$x){}}$a=[1];$o=new C01Box($a[0]);"###);
    runtime(r###"class C01Box{public function __construct(&$x){}}$x=[1];$o=new C01Box($x);"###, Error::UnsupportedValue);
}

#[test]
fn constructor_reference_survives_owner_replacement() {
    good(r###"function replace_holder(&$h){$h=new stdClass();$h->v=90;for($i=0;$i<5000;$i++){$t=new stdClass();}return 3;}class C01Box{public $v;public function __construct(&$x,$n){$x+=$n;$this->v=$x;}}$h=new stdClass();$h->v=2;$o=new C01Box($h->v,replace_holder($h));echo $o->v,":",$h->v;"###, b"5:90");
}
