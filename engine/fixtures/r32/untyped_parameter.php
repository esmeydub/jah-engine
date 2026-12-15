<?php
class A { function f(int $x) { return $x; } }
class B extends A { function f($x) { return $x; } }
$b = new B; var_dump($b->f('wide')); var_dump($b->f(null));
