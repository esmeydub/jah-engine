<?php
$f=function(array ...$r):int{return count($r[0])+count($r[1]);};echo $f([1,2],[3]),'|',call_user_func_array($f,[[1],[2,3,4]]);
