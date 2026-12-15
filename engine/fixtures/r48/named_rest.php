<?php
$f=function(...$r){foreach($r as $k=>$v){echo $k,':',$v,';';}};call_user_func_array($f,[7=>'A',2=>'B','z'=>'C','r'=>'D']);
