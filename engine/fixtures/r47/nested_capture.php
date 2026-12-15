<?php
$f=fn(int $x=7):Closure=>fn(int $y=35):int=>$x+$y; $g=$f(); echo $g(), '|', call_user_func_array($g,['y'=>1]);
