<?php
class C {public function f($x=2+3){return $x;}}
$o=new C;$n=null;var_dump($o?->f(),$n?->f(),$o?->f(8));
