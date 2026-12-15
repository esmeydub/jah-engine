<?php
class A { private function f() { return 1; } }
class B extends A { function f(int $n): int { return $n + 1; } }
$b = new B; var_dump($b->f(4));
