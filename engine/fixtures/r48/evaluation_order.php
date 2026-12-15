<?php
function mark48($s){echo $s;return $s;}$f=function($a='A',...$r){echo '|',$a,'|';foreach($r as $k=>$v){echo $k,':',$v,';';}};call_user_func_array($f,['z'=>mark48('Z'),'a'=>mark48('X'),'q'=>mark48('Q')]);
