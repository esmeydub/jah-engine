<?php
interface I {}
interface J {}
class Both implements I, J {}
class A {}
class Utility {
    public static function keep((I&J)|A $value): (I&J)|A { return $value; }
}
$both = new Both();
$other = new A();
var_dump(Utility::keep($both) === $both, Utility::keep($other) === $other);
