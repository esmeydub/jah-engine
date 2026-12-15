<?php
class C {public function f($x){echo 'M';return $x;}}
function effect(){echo 'E';return 8;}
$o=new C();$n=null;
try{var_dump($n?->f(effect()),$o?->f(effect()));}finally{echo 'F';}
