<?php
namespace One;
interface I { function f(int $n): ?int; }
namespace Two;
use One\I as Contract;
class C implements Contract { function f(?int $n): int { return $n ?? 4; } }
$c = new C; var_dump($c->f(null));
