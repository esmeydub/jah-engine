<?php
$a=[1,2];$f=function(...$r):array{$x=$r[0];$x[0]=42;return $x;};$b=call_user_func_array($f,[$a]);echo $a[0],'|',$b[0];$c=$f($a);echo '|',$a[0],'|',$c[0];
