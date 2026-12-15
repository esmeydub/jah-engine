<?php $x=3; $f=fn()=>function() use(&$x){++$x; return $x;}; $g=$f(); echo $g(); echo $g(); echo $x;
