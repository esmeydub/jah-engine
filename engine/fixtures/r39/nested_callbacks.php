<?php
function combine($a, $b) { return $a + $b; }
function call_twice($callback, $a, $b) {
    return call_user_func_array($callback, [$a, $b]);
}
echo call_twice('combine', 5, 9), "\n";
$cb = 'combine';
echo call_user_func($cb, 12, 2), "\n";
