<?php
class A { static function f(): self { return new A; } }
class B extends A { static function f(): self { return new B; } static function g(): parent { return new A; } }
$b = B::f(); $a = B::g(); echo get_class($b), '|', get_class($a), "
";
