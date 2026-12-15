<?php
interface A { function f(int $x); }
class B implements A { function f(?int $x) { var_dump($x); } }
$b = new B; $b->f(null); $b->f(7);
