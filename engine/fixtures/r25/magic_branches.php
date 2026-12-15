<?php
function F($x){if ($x) {echo __FUNCTION__,'|';} echo $x ? __METHOD__ : 'no',"\n";}
F(true); F(false);
class C { public function value(){if (true) {echo __CLASS__,'|';} return __METHOD__;}}
$c=new C; echo $c->value(),'|',__CLASS__,"\n";
