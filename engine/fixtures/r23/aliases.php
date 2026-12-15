<?php
$x = '17';
$r =& $x;
var_dump(is_string($r), is_numeric($r), is_int($x));
$r = 17;
var_dump(is_int($x), is_string($r), is_numeric($r));
$a = [1, 2];
$b = $a;
var_dump(is_array($a), is_array($b), is_scalar($a));
$b[0] = 9;
echo $a[0], '|', $b[0], '|', gettype($a), "\n";
