<?php
function mark46($s){echo $s;return $s;} function join46($a='A',$b='B',$c='C'){echo $a,$b,$c;}
call_user_func_array('join46',['c'=>mark46('C'),'a'=>mark46('A')]);
