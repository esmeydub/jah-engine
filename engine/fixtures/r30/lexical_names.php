<?php
namespace Demo;
use const PHP_INT_SIZE as Size;
class Base {}
class Child extends Base {public $label=__CLASS__.':'.parent::class;public function show($s=__METHOD__.'@'.self::class,$n=Size*2){echo $s,'|',$n,"\n";}}
function where($s=__FUNCTION__.':'.__NAMESPACE__,$n=__LINE__+1){echo $s,'|',$n,"\n";}
$o=new Child;echo $o->label,"\n";$o->show();where();
