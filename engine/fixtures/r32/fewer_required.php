<?php
class A { function f($x, $y) { return $x + $y; } }
class B extends A { function f($x, $y = 10) { return $x + $y; } }
$b = new B; echo $b->f(2), '|', $b->f(2, 3), "
";
