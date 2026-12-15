<?php
$n=7; $f=function($a=2+3,$b=4) use($n) {return $n+$a+$b;}; $n=100;
echo $f(), '|', call_user_func($f,1), '|', call_user_func_array($f,['b'=>10]), '|', $n;
