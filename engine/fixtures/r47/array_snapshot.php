<?php
$a=[1,2]; $f=function(array $v):array { $v[0]=42; return $v; }; $b=call_user_func_array($f,[$a]); echo $b[0], '|', $a[0];
