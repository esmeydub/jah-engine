<?php
class A {}
class B extends A {}
function nameOf(A $value): string { return get_class($value); }
echo nameOf(new A()), "\n";
echo nameOf(new B()), "\n";
