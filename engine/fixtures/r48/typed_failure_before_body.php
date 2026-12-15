<?php
$f=function(int ...$r){echo 'body';};echo 'before';try{$f(1,[]);}catch(TypeError $e){echo '|caught';}try{call_user_func_array($f,['bad'=>[]]);}catch(TypeError $e){echo '|caught';}echo '|after';
