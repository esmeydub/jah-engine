<?php
interface A { function f(): ?int; }
interface B extends A { function f(): int; }
class C implements B { function f(): int { return 17; } }
$c = new C; var_dump($c->f());
