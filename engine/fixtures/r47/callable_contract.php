<?php
$twice=fn(int $v):int=>$v*2; $f=function(callable $cb, int $v):int{return $cb($v);}; echo $f($twice,21), '|', call_user_func_array($f,[$twice,3]);
