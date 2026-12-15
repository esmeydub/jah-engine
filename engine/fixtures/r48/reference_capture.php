<?php
$v=10;$f=function(...$r)use(&$v){$v=$v+count($r);return $v;};echo $f(1,2),'|',call_user_func_array($f,['a'=>1]),'|',$v;
