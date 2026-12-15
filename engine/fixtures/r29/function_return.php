<?php
function select($a){
    foreach($a as $v):
        if($v>2): return $v; endif;
    endforeach;
    return 0;
}
echo select([1,3]),":",select([1,2]);
