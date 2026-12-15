<?php
$a=[[1,2],[3,4],[5,6]];
foreach($a as $k=>[$x,$y]) { if($k===1){continue;} echo $k,':',$x,$y,';'; }
foreach($a as list($p,$q)){echo $p,$q;break;}
foreach([[8,9]] as $x=>[$x,$z]) { echo ':',$x,':',$z; }
