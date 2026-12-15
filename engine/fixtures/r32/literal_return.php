<?php
interface A { function f(): bool; }
class B implements A { function f(): true { return true; } }
$b = new B; var_dump($b->f());
