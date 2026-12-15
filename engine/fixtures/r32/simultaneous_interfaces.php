<?php
interface I { function f(): ?int; }
interface J { function f(): int; }
class C implements I, J { function f(): int { return 11; } }
$c = new C; var_dump($c->f());
