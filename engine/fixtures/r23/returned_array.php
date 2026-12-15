<?php
function produce(&$x) { $b = [0, 2]; $b[0] =& $x; return $b; }
$a = [1];
echo is_array(produce($a[0])), '|';
$b = $a;
$b[0] = 9;
echo $a[0], '|', $b[0], "\n";
