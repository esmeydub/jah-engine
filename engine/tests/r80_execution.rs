#![forbid(unsafe_code)]
use php_rust_engine::{
    execution::{units, ArrayMode},
    ini::Settings,
};
fn outputs(s: &str, expected: &[u8]) {
    for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
        let path = std::env::current_dir().unwrap().join("case.php");
        let out = units::run(s.as_bytes().to_vec(), path, mode, Settings::displayed()).unwrap();
        assert_eq!(out, expected);
    }
}

#[test]
fn delayed() {
    outputs(
        r#"<?php function g(){echo 'a';yield 2;echo 'b';} $it=g();echo 'X';echo $it->current(),$it->current();echo 'Y';$it->next();"#,
        b"Xa22Yb",
    );
}

#[test]
fn send_value() {
    outputs(
        r#"<?php function g(){$x=yield 2;yield $x+4;return 9;}$g=g();echo $g->send(3);$g->next();echo $g->getReturn();"#,
        b"79",
    );
}

#[test]
fn send_delegate() {
    outputs(
        r#"<?php function inner(){$x=yield 'one';yield $x;return 7;}function outer(){$r=yield from inner();yield $r;}$g=outer();echo $g->send('hi');$g->next();echo $g->current();"#,
        b"hi7",
    );
}

#[test]
fn key_progress() {
    outputs(
        r#"<?php function g(){yield 8=>1;yield 'z'=>2;yield 3;}foreach(g() as $k=>$v){echo $k,$v;}"#,
        b"81z293",
    );
}

#[test]
fn branches() {
    outputs(
        r#"<?php function g(){for($i=0;$i<4;$i++){if($i==1){continue;}if($i==3){break;}yield $i;}}foreach(g() as $v){echo $v;}"#,
        b"02",
    );
}

#[test]
fn early_stop() {
    outputs(
        r#"<?php function g(){yield 8;echo 'more';yield 9;} $g=g();foreach($g as $x){echo $x;break;}echo $g->current();"#,
        b"88",
    );
}

#[test]
fn delegated_keys() {
    outputs(
        r#"<?php function g(){yield 'k'=>5;yield from ['k'=>2,'j'=>4];} $a=iterator_to_array(g());echo $a['k'],$a['j'],iterator_count(g());"#,
        b"243",
    );
}

#[test]
fn array_iterator() {
    outputs(
        r#"<?php function g(){yield from new ArrayIterator([3,8]);yield from new EmptyIterator();}echo iterator_count(g());"#,
        b"2",
    );
}

#[test]
fn aggregate() {
    outputs(
        r#"<?php class Bag implements IteratorAggregate{public function getIterator():Traversable{yield 4; yield 8;}}function g(){yield from new Bag();}foreach(g() as $v)echo $v;"#,
        b"48",
    );
}

#[test]
fn suspended_receiver() {
    outputs(
        r#"<?php class Box{public $n=8; public function run(){yield 1;yield $this->n;}}$b=new Box();$g=$b->run();echo $g->current();unset($b);$g->next();echo $g->current();"#,
        b"18",
    );
}

#[test]
fn generator_hook() {
    outputs(
        r#"<?php class P{public $x=3 {get{yield 1;yield $this->x;}}}$p=new P();foreach($p->x as $v){echo $v;}"#,
        b"13",
    );
}

#[test]
fn abort_finally() {
    outputs(
        r#"<?php function g(){try{try{yield 1;}finally{echo 'in';}}finally{echo 'out';}}$g=g();$g->rewind();unset($g);echo '!';"#,
        b"inout!",
    );
}

#[test]
fn throw_and_resume() {
    outputs(
        r#"<?php function g(){try{yield 4;}catch(RuntimeException $e){yield $e->getMessage();}finally{echo 'done';}}$g=g();echo $g->throw(new RuntimeException('ok'));$g->next();"#,
        b"okdone",
    );
}

#[test]
fn throw_delegate() {
    outputs(
        r#"<?php function child(){try{yield 8;}catch(Exception $e){yield 5;}}function wrap(){yield from child();yield 2;}$g=wrap();echo $g->throw(new Exception());$g->next();echo $g->current();"#,
        b"52",
    );
}

#[test]
fn throw_escape() {
    outputs(
        r#"<?php function g(){try{yield 1;throw new Exception('out');}finally{echo 'f';}}$g=g();try{$g->next();}catch(Exception $e){echo $e->getMessage();}echo (int)$g->valid();"#,
        b"fout0",
    );
}

#[test]
fn alternating() {
    outputs(
        r#"<?php function g($n){yield $n;yield $n+1;}$x=g(7);$y=g(2);echo $x->current(),$y->current();$y->next();echo $y->current(),$x->current();"#,
        b"7237",
    );
}

#[test]
fn trait_yield() {
    outputs(
        r#"<?php trait Stream{public function run(){yield $this->x;}}class C{use Stream; public $x=7;} $obj=new C();echo $obj->run()->current();"#,
        b"7",
    );
}

#[test]
fn unpack_spl() {
    outputs(
        r#"<?php function g(){list($v)=yield;yield $v;}$a=new SplFixedArray(1);$a[0]='ok';echo g()->send($a);"#,
        b"ok",
    );
}
