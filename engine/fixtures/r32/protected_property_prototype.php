<?php
abstract class P { protected $foo; }
class C1 extends P { protected $foo = 1; }
class C2 extends P { protected $foo = 2; static function read($c) { return $c->foo; } }
var_dump(C2::read(new C2)); var_dump(C2::read(new C1));
