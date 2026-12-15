<?php
$x=10; $f=fn($x=7)=>fn($z=35)=>$x+$z; $g=$f(); echo $g(), '|', call_user_func_array($g,['z'=>1]), '|', $x;
