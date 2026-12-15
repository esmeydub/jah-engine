<?php
interface A { function f(); }
class B implements A { function f(): int { return 5; } }
$b = new B; var_dump($b->f());
