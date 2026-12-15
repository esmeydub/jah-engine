<?php
for($i=0;$i<4;$i++):
    foreach([1,2] as $v):
        switch($i):
        case 1: continue 3;
        case 3: break 3;
        default: echo $i,$v,":";
        endswitch;
    endforeach;
endfor;
echo "end",$i;
