<?php
$f=fn(int ...$r):array=>$r; $v=$f(7,8);echo count($v),'|',$v[0],'|',$v[1];$v=call_user_func_array($f,['last'=>9]);echo '|',$v['last'];
