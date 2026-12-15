<?php
function combine($x, $y) { $t = $x * 2; return $t + $y; }
$s = 0;
for ($i = 0; $i < 50000; $i++) { $s += combine($i, 3); }
echo $s;
