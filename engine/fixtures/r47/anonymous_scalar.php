<?php
$f=function(int $x, string $s='x'): string { return $s . $x; }; echo $f('42'), '|', call_user_func($f, 7, 'n');
