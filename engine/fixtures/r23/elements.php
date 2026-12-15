<?php
$a = [10];
$r =& $a[0];
$b = $a;
echo gettype($r), '|', gettype($a), '|', is_array($a), '|';
$r = 20;
echo $a[0], '|', $b[0], '|', is_int($r), "\n";
