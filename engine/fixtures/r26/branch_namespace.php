<?php
namespace Demo;
function f($x){return [$x, $x+1];}
$a=0;$b=0;
if (true) { [$a,$b]=f(3); }
false && ([$a,$b]=[9,9]);
for($i=0;$i<2;$i++){list($a,$b)=[$a+1,$b+1];}
echo $a,':',$b;
