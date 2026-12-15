<?php
$f=function(int ...$r){var_dump($r);};$f('7',8);call_user_func_array($f,['z'=>'9']);
