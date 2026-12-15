<?php
class A {public function pick($x=2+3){return $x;}}
class B {public function pick($x=3*4){return $x;}}
$a=new A;$b=new B;echo $a->pick(),'|',$b->pick(),'|',$a->pick(9),'|',$b->pick(8),"\n";
