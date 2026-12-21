#![forbid(unsafe_code)]
use php_rust_engine::{
    compiler::{compile_with_php_diagnostics as compile, DEFAULT_LIMITS, OUTPUT_LIMIT},
    execution::ArrayMode,
};
fn outputs(s: &str, expected: &[u8]) {
    let program = compile(s.as_bytes(), DEFAULT_LIMITS).unwrap();
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let (outcome, fatal) =
            program.run_with_file(DEFAULT_LIMITS, OUTPUT_LIMIT, mode, b"case.php", true);
        assert!(fatal.is_none(), "{mode:?}: {fatal:?}");
        outcome.result.unwrap();
        assert_eq!(outcome.output, expected, "{mode:?}");
    }
}

#[test]
fn flow77_guard() {
    outputs(
        r#"<?php function walk($a){yield $a; if($a>0){yield from walk($a-1); yield from [$a+5];}yield $a+1;}foreach(walk(2) as $v) echo $v;"#,
        b"21016273",
    );
}

#[test]
fn flow77_aggregate() {
    outputs(
        r#"<?php class Rows implements IteratorAggregate { public function getIterator(): Traversable { yield 'x'=>12; yield 7; } } foreach(new Rows as $k=>$v){echo $k,$v;}"#,
        b"x1207",
    );
}

#[test]
fn flow77_covariant() {
    outputs(
        r#"<?php interface Source {function rows(): Iterator;} class Log implements Source {function rows():Generator {yield 13;}} $x=new Log(); echo $x->rows()->current();"#,
        b"13",
    );
}

#[test]
fn flow77_delegate() {
    outputs(
        r#"<?php class Events implements IteratorAggregate { public function getIterator(): Traversable {yield 42;}} function rows(){yield from new Events; yield 3;} foreach(rows() as $v) {echo $v;}"#,
        b"423",
    );
}

#[test]
fn flow77_fiber() {
    outputs(
        r#"<?php function leaf(){yield 4;Fiber::suspend(8);yield 9;} function parentGen(){yield from leaf();} $g=parentGen(); $f=new Fiber(function() use($g){echo $g->current();$g->next();echo $g->current();});echo $f->start();$f->resume();"#,
        b"489",
    );
}

#[test]
fn flow77_capture() {
    outputs(
        r#"<?php $x=12; $f=new Fiber(function() use($x){Fiber::suspend($x);return $x+1;}); $x=4; echo $f->start();$f->resume();echo $f->getReturn();"#,
        b"1213",
    );
}

#[test]
fn spl_probe() {
    outputs(
        r#"<?php spl_autoload_register(function ($name) { echo $name; }); class_exists('MissingClass');"#,
        b"MissingClass",
    );
}

#[test]
fn spl_named() {
    outputs(
        r#"<?php function loadIt($n){echo $n;}spl_autoload_register('loadIt');echo (int)class_exists('A'),(int)spl_autoload_unregister('loadIt'),(int)class_exists('B');"#,
        b"A010",
    );
}

#[test]
fn spl_order() {
    outputs(
        r#"<?php spl_autoload_register(function ($n){echo '1',$n;return true;});spl_autoload_register(function ($n){echo '2',$n;},true,true);echo (int)class_exists('X');"#,
        b"2X1X0",
    );
}

#[test]
fn spl_known() {
    outputs(
        r#"<?php class C{} interface I{} spl_autoload_register(function ($n){echo 'bad';});echo (int)class_exists('C'),(int)class_exists('I'),(int)interface_exists('I'),(int)interface_exists('D',false);"#,
        b"1010",
    );
}

#[test]
fn spl_recursive() {
    outputs(
        r#"<?php spl_autoload_register(function ($name){echo $name,(int)class_exists($name);});echo (int)class_exists('Absent');"#,
        b"Absent00",
    );
}

#[test]
fn spl_exception() {
    outputs(
        r#"<?php spl_autoload_register(function ($name){throw new Exception($name);});try{class_exists('NotHere');}catch(Exception $e){echo $e->getMessage();}"#,
        b"NotHere",
    );
}

#[test]
fn spl_dynamic() {
    outputs(
        r#"<?php spl_autoload_register(function ($n){echo $n;}); $v='\Sample'; echo (int)class_exists($v);"#,
        b"Sample0",
    );
}

#[test]
fn spl_ctor() {
    outputs(
        r#"<?php spl_autoload_register(function ($n){echo $n;}); try{new Other();}catch(Error $e){echo $e->getMessage();}"#,
        b"OtherClass \"Other\" not found",
    );
}

#[test]
fn objects_private_pair() {
    outputs(
        r#"<?php class A{private $x=1;function a(){return $this->x;}}class B extends A{private $x=2;function b(){return $this->x;}}$b=new B;echo $b->a(),$b->b();"#,
        b"12",
    );
}

#[test]
fn objects_private_public() {
    outputs(
        r#"<?php class A{private int $p=4;function put($n){$this->p=$n;}function read(){return $this->p;}}class B extends A{public string $p='b';}$b=new B;$b->put(3);$b->p='c';echo $b->read(),$b->p;"#,
        b"3c",
    );
}

#[test]
fn objects_private_three() {
    outputs(
        r#"<?php class A{private $x='a';function a(){return $this->x;}} class B extends A{protected $x='b';function b(){return $this->x;}} class C extends B{public $x='c';}$o=new C;echo $o->a(),$o->b(),$o->x;"#,
        b"acc",
    );
}

#[test]
fn objects_private_vars() {
    outputs(
        r#"<?php class A{private $x=5;function read(){return get_object_vars($this)['x'];}}class B extends A{public $x=6;}$b=new B;echo $b->read(),get_object_vars($b)['x'];"#,
        b"56",
    );
}

#[test]
fn objects_private_array() {
    outputs(
        r#"<?php class A{private $x=[1];function set(){ $this->x[0]=7;}function get(){return $this->x[0];}}class B extends A{public $x=[2];}$o=new B;$o->set();$o->x[0]=8;echo $o->get(),$o->x[0];"#,
        b"78",
    );
}

#[test]
fn objects_private_alias() {
    outputs(
        r#"<?php class A{private $x=4;function a(){return $this->x;}}class B extends A{public $x=5;}$o=new B;$v=&$o->x;$v=2;echo $o->a(),$o->x;"#,
        b"42",
    );
}

#[test]
fn objects_private_unset() {
    outputs(
        r#"<?php class A{private $x=2;function a(){return $this->x;}}class B extends A{public $x=3;}$o=new B;unset($o->x);echo $o->a(),(int)isset($o->x);"#,
        b"20",
    );
}

#[test]
fn objects_private_compare() {
    outputs(
        r#"<?php class A{private $x=1;}class B extends A{public $x=2;} $a=new B;$b=new B;echo (int)($a==$b);$b->x=1;echo (int)($a==$b);"#,
        b"10",
    );
}

#[test]
fn objects_inherited_missing() {
    outputs(
        r#"<?php class A{private $x=3;}class B extends A{function read(){return $this->x??'none';}}echo (new B)->read();"#,
        b"none",
    );
}

#[test]
fn version_constants() {
    outputs(
        r#"<?php echo PHP_VERSION_ID,':',PHP_VERSION,':',PHP_SAPI,':',PHP_MAJOR_VERSION,PHP_MINOR_VERSION,PHP_RELEASE_VERSION;"#,
        b"80427:8.4.27:cli:8427",
    );
}

#[test]
fn version_lookup() {
    outputs(
        r#"<?php echo (int)defined('PHP_SAPI'),':',constant('PHP_VERSION_ID'),DIRECTORY_SEPARATOR,PATH_SEPARATOR;"#,
        b"1:80427/:",
    );
}

#[test]
fn braced_keys() {
    outputs(
        r#"<?php $a=['a'=>3,'01'=>'x'];echo "{$a['a']}:{$a["01"]}";"#,
        b"3:x",
    );
}

#[test]
fn braced_members() {
    outputs(
        r#"<?php class X{public $a=3;} $o=new X;echo "a={$o->a}";"#,
        b"a=3",
    );
}

#[test]
fn braced_doc() {
    outputs(
        r#"<?php class X{public $p=7;} $o=new X; $a=['name'=>'Y'];echo <<<E
{$o->p}:{$a['name']}
E;"#,
        b"7:Y",
    );
}

#[test]
fn override_iterator() {
    outputs(
        r#"<?php class Feed implements IteratorAggregate { #[\Override] public function getIterator(): Traversable { yield 11; yield 13; } } foreach(new Feed() as $n)echo $n;"#,
        b"1113",
    );
}

#[test]
fn override_generator() {
    outputs(
        r#"<?php interface I{public function rows(): Iterator;} class Rows implements I { #[\Override] public function rows():Generator {yield 'y';} } $r=new Rows;echo $r->rows()->current();"#,
        b"y",
    );
}
