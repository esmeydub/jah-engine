<?php
foreach([[1,2],[3,4]] as $k=>[$a,$b]):
    if($k===0): continue; endif;
    echo $k,":",$a,":",$b;
endforeach;
