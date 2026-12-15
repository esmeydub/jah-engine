<?php
$a=new stdClass();$a->v=1;$f=function(object ...$r):object{$x=$r[0];$x->v=42;return $x;};$b=call_user_func_array($f,[$a]);echo $a->v,'|',$b->v;
