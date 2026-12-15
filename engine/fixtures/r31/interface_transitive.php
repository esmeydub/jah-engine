<?php
interface I0 {function f();} interface I1 extends I0 {} interface I2 {function g();} interface I3 extends I1,I2 {}
class A implements I3 {public function f(){return 3;} public function g(){return 4;}}
class B extends A {} interface Other {}
$b=new B; var_dump($b instanceof I0,$b instanceof I1,$b instanceof I2,$b instanceof I3,$b instanceof A,$b instanceof Other); echo $b->f(),$b->g();
