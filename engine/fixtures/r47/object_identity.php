<?php
$a=new stdClass(); $f=fn(object $x):object=>$x; $b=call_user_func_array($f,[$a]); $b->v=42; echo $a->v;
