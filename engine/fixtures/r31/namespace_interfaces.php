<?php
namespace X { interface I1 {function f();} interface I2 {function g();} }
namespace Y { use X\I1 as A; use X\I2 as B; interface Both extends A,B {} class C implements Both {public function f(){return 1;} public function g(){return 2;}} $c=new C; var_dump($c instanceof A,$c instanceof B,$c instanceof Both); echo $c->f(),$c->g(); }
