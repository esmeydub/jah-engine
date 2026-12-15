<?php
class A { protected static function value() { return 1; } }
class B extends A { protected static function value() { return 2; } }
class C extends A { static function read() { return B::value(); } }
var_dump(C::read());
