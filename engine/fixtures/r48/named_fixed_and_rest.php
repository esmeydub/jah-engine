<?php
$f=function($a='A',$b='B',...$r){echo $a,$b,'|';foreach($r as $k=>$v){echo $k,':',$v,';';}};call_user_func_array($f,['z'=>'Z','b'=>'Q','r'=>'R']);echo '|';call_user_func_array($f,[12=>'X',3=>'Y',9=>'W','extra'=>'E']);
