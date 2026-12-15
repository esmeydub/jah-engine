<?php
function typed46(int $a=4, string $b="X"){echo $a,$b;}
call_user_func("typed46"); call_user_func_array("typed46",["b"=>"Y"]);
