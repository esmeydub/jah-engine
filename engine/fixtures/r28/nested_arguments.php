<?php
class C {public function f($x){echo 'M';return $x;}}
function side(){echo 'S';return 5;}
$o=new C();$n=null;
var_dump($o?->f($n?->f(side())),$n?->f($o?->f(side())),$o?->f($o?->f(side())));
