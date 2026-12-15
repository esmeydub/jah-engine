<?php
class Alpha {public function Name(){return __FUNCTION__;} public static function Which(){return __METHOD__;}}
function GlobalF(){return __FUNCTION__;}
$a=new Alpha; echo $a->Name(),'|',Alpha::Which(),'|',GlobalF(),'|',__CLASS__,'|',__TRAIT__,"\n";
