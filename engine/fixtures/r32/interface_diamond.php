<?php
interface I { function f(int $n): ?int; }
interface J extends I {}
interface K extends I {}
interface L extends J, K { function f(?int $n): int; }
class C implements L { function f(?int $n): int { return $n ?? 9; } }
$c = new C; var_dump($c->f(null));
