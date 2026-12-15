<?php
interface I {}
interface J {}
class Both implements I, J {}
class A {}
function nameOf((I&J)|A $value): string { return get_class($value); }
echo nameOf(new Both()), "\n";
echo nameOf(new A()), "\n";
