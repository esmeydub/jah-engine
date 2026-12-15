<?php
namespace Example;
class Thing {public function get($x){return $x+1;}}
$a=new Thing();$n=null;
var_dump($a?->get(7),$n?->get(8));
