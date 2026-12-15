<?php
class A { private function value() { return 'private'; } }
class B extends A { function call() { return $this->value(); } }
class C extends B { function value() { return 'public'; } }
$c = new C; echo $c->call(), "
";
