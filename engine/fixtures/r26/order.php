<?php
function rhs(){echo 'R';return [8,9];}
function keyAt(&$i){echo 'K';return $i++;}
function targetAt(&$i){echo 'L';return $i++;}
$i=0;$j=0;$a=[];
[keyAt($i)=>$a[targetAt($j)],keyAt($i)=>$a[targetAt($j)]]=rhs();
echo ':',$i,':',$j,':',$a[0],':',$a[1];
