<?php
abstract class A { abstract function f($x); }
class B extends A { function f($x, $extra = 5) { return $x + $extra; } }
$b = new B; echo $b->f(3), '|', $b->f(3, 9), "
";
