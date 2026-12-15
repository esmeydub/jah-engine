<?php
class A { function f(): int|string { return 'parent'; } }
class B extends A { function f(): int { return 23; } }
$b = new B; var_dump($b->f());
