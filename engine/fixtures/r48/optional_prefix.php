<?php
$f=fn(int $x=7,int ...$r):int=>$x+count($r); echo $f(),'|',$f(10),'|',$f(10,11,12),'|',call_user_func_array($f,['z'=>8]);
