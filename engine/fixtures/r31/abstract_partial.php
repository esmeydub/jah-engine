<?php
interface I {function f();} abstract class A implements I {} abstract class B extends A {abstract function f();} class C extends B {public function f(){return 5;}}
$c=new C; var_dump($c instanceof I,$c->f());
