<?php
function mix46($a, $b=2, $c=3) { return $a*100+$b*10+$c; }
$f='mix46'; echo $f(1), '|', call_user_func($f, 4, 5), '|', $f(6, 7, 8);
