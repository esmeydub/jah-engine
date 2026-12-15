<?php
function mix46($a, $b=2, $c=3) { return $a*100+$b*10+$c; }
echo call_user_func_array('mix46', ['c'=>9, 'a'=>1]), '|', call_user_func_array('mix46', [17=>4, 'c'=>6]);
