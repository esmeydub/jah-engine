<?php
interface I {}
class A {}
class B implements I {}
function nameOf(A|I $value): string { return get_class($value); }
echo nameOf(new A()), "\n";
echo nameOf(new B()), "\n";
