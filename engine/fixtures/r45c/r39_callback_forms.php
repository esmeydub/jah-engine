<?php
function increment($n) { return $n + 1; }
class Calculator {
    public function multiply($a, $b) { return $a * $b; }
    public static function subtract($a, $b) { return $a - $b; }
    public function __invoke($n) { return $n + 1; }
}
$object = new Calculator();
$cb = [$object, 'multiply'];
echo call_user_func($cb, 3, 4), "\n";
echo call_user_func(['Calculator', 'subtract'], 10, 3), "\n";
echo call_user_func('Calculator::subtract', 8, 5), "\n";
$cb = $object;
echo $cb(9), "\n";
$cb = ['Calculator', 'subtract'];
echo $cb(7, 2), "\n";
