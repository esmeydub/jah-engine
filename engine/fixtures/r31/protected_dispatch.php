<?php
class A{protected function f($n){return $n+1;} public function call($n){return $this->f($n);}} class B extends A{protected function f($n){return $n+3;}}
$b=new B; echo $b->call(4);
