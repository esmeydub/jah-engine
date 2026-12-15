<?php
class A {public int $x=1;protected ?int $y=null; public function set($n){$this->x=$n;$this->y=$n+1;return $this->x;}} class B extends A {public int $x=2;public function y(){return $this->y;}}
$b=new B;var_dump($b->x,$b->y(),$b->set("3"),$b->x,$b->y());
