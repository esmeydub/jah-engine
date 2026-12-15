<?php
class C {public function f($x=3){echo 'M';return $x;}}
function side(){echo 'A';return 5;}
$o=new C();$n=null;
var_dump($o?->f(),$n?->f(side()),$o?->f(x:side()));
