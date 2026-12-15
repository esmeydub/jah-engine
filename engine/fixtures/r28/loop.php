<?php
$o=new stdClass();$o->p=7;
for($i=0;$i<6;$i++){if($i%2===0){$v=$o;}else{$v=null;}var_dump($v?->p);}
