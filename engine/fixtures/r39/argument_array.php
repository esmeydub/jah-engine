<?php
function sum($a, $b) { return $a + $b; }
class MathCall { public static function mul($a, $b) { return $a * $b; } }
echo call_user_func_array('sum', [10, 25]), "\n";
$values = [2, 9];
echo call_user_func_array('sum', $values), "\n";
echo call_user_func_array(['MathCall', 'mul'], [3, 7]), "\n";
echo call_user_func_array(callback: 'sum', args: [6, 8]), "\n";
