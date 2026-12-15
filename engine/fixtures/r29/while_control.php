<?php
$i=0;
while($i<6):
    $i++;
    if($i===2): continue; endif;
    if($i===5): break; endif;
    echo $i;
endwhile;
echo ":",$i;
