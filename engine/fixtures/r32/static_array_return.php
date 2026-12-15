<?php
class A { static function f(): mixed { return 0; } }
class B extends A { static function f(): array { return [3, 4]; } }
echo count(B::f()), "
";
