<?php
$f=function(...$r){echo count($r),'|'; if(count($r)>0){echo $r[0],'|';}}; $f();$f(3);call_user_func($f,4,5,6);
