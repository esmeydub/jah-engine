<?php
class A { function f(): mixed { return 1; } }
class B extends A { function f(): ?int { return null; } }
$b = new B; var_dump($b->f());
