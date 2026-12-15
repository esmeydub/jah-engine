<?php
function sum48(int $a=5,int ...$r):int{$s=$a;foreach($r as $v){$s+=$v;}return $s;} $n='sum48';echo sum48(1,2,3),'|',$n(),'|',$n(10,20,30),'|',call_user_func('sum48',3,4,5),'|',call_user_func_array('sum48',['z'=>9]);
