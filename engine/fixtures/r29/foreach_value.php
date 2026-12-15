<?php
$a=[1,2,3];$b=$a;
foreach($a as $k=>$v):
    $a[$k]=9;
    if($v===2): continue; endif;
    echo $k,":",$v,";";
endforeach;
echo $b[0],":",$a[0];
