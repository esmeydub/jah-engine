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
fn hook_write() {
    outputs(
        r#"<?php class Test {public int $v { get => $this->v + 3; set => $value * 2; }}$t=new Test;$t->v=4;echo $t->v;"#,
        b"11",
    );
}

#[test]
fn hook_backed() {
    outputs(
        r#"<?php class Test {public int $v=1 {get {echo 'read';return $this->v;} set {$this->v=$value+1;}}}$t=new Test;$t->v=8;echo $t->v;"#,
        b"read9",
    );
}

#[test]
fn hook_virtual() {
    outputs(
        r#"<?php class Box {public int $n=9; public int $double { get => $this->n*2; }}$b=new Box;echo $b->double;"#,
        b"18",
    );
}

#[test]
fn hook_order() {
    outputs(
        r#"<?php class Item {public int $n=3 { get {echo 'g';return $this->n;} set {echo 's';$this->n=$value;} }} $x=new Item;$x->n+=5;echo $x->n;"#,
        b"gsg8",
    );
}

#[test]
fn magic_read() {
    outputs(
        r#"<?php class Record {function __get($name){return 'value-'.$name;}} $r=new Record;echo $r->seven;"#,
        b"value-seven",
    );
}

#[test]
fn magic_write() {
    outputs(
        r#"<?php class Store {private $entry;function __set($name,$val){$this->entry=$name.$val;}function __get($name){return $this->entry;}}$s=new Store;$s->left=3;echo $s->right;"#,
        b"left3",
    );
}

#[test]
fn magic_isset() {
    outputs(
        r#"<?php class Rec {function __isset($k){echo 'i';return $k==='v';}function __get($k){echo 'g';return 6;}}$s=new Rec;echo $s->v??9,$s->u??4;"#,
        b"ig6i4",
    );
}

#[test]
fn magic_unset() {
    outputs(
        r#"<?php class Row {function __unset($k){echo 'unset.'.$k;}}$s=new Row;unset($s->unused);"#,
        b"unset.unused",
    );
}

#[test]
fn magic_call() {
    outputs(
        r#"<?php class Logger {function __call($n,$args){return $n.$args[0].$args[1];}}echo (new Logger)->line(2,7);"#,
        b"line27",
    );
}

#[test]
fn magic_text() {
    outputs(
        r#"<?php class Thing {function __toString(){return 'five';}}$o=new Thing;echo $o,':'.$o;"#,
        b"five:five",
    );
}

#[test]
fn clone_independent() {
    outputs(
        r#"<?php class Entry{public int $k=2;function __clone(){$this->k++;}}$a=new Entry;$b=clone $a;echo $a->k,$b->k;"#,
        b"23",
    );
}

#[test]
fn array_protocol() {
    outputs(
        r#"<?php class Bag implements ArrayAccess {public $items=[];function offsetGet($k):mixed{return $this->items[$k];}function offsetSet($k,$v):void{$this->items[$k]=$v;}function offsetUnset($k):void{unset($this->items[$k]);}function offsetExists($k):bool{return isset($this->items[$k]);}}$a=new Bag;$a['k']=57;echo $a['k']??3;unset($a['k']);echo $a['k']??8;"#,
        b"578",
    );
}

#[test]
fn object_capture() {
    outputs(
        r#"<?php class Entry{function __get($k){return $k;}}$r=new Entry;$fn=function()use($r){echo $r->kept;};unset($r);$x=new Entry;$fn();"#,
        b"kept",
    );
}

#[test]
fn hook_inherit() {
    outputs(
        r#"<?php class ParentBox {public int $v {get => 1;}}class ChildBox extends ParentBox {public int $v=7;}echo (new ChildBox)->v;"#,
        b"1",
    );
}

#[test]
fn magic_scope() {
    outputs(
        r#"<?php class A {private $v=3;function __get($k){return $this->v+2;}function inside(){return $this->v;}}$o=new A;echo $o->inside(),$o->v;"#,
        b"35",
    );
}

#[test]
fn magic_inline() {
    outputs(
        r#"<?php class Token{function __toString(){return 'x';}}?>before<?php echo new Token; ?>after"#,
        b"beforexafter",
    );
}

#[test]
fn magic_ref() {
    outputs(
        r#"<?php class Box {public $x; function __get($k){return $this->x;}} $v=2;$a=new Box;$a->x=&$v;$v=7;echo $a->value;$a->x=11;echo $v;unset($v);$v=3;echo $a->x;"#,
        b"71111",
    );
}

#[test]
fn magic_alias_pair() {
    outputs(
        r#"<?php class Pair{public $left;public $right;function __get($k){return $this->left;}}$n=2;$p=new Pair;$p->left=&$n;$p->right=&$n;$p->right=34;echo $p->other,$n;"#,
        b"3434",
    );
}
