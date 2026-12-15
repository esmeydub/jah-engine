<?php
namespace Dynamic;
class Example {
    public static function first($n=3) { return $n+1; }
    public static function second($n=5) { return $n+2; }
}
$method='first';
echo Example::$method(), '|';
$method='second';
echo Example::$method(8), "\n";
