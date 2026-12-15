<?php
function once(&$x) { $x += 1; return $x; }
$x = 0;
var_dump(is_int(once($x)), $x, is_int($x++), $x, is_string(value: 'x'));
function name_of(): callable { return 'IS_INTEGER'; }
echo name_of(), "\n";
