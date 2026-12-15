<?php
$a=[1,2,3,4,5];$b=$a;
foreach($a as &$v):
    if($v===2): continue; endif;
    if($v===4): break; endif;
    $v+=10;
endforeach;
$v=99;unset($v);
echo $a[0],":",$a[1],":",$a[2],":",$a[3],":",$a[4],":",$b[0];
