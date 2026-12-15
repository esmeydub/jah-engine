<?php
class A {public int $x; public ?int $y; public function init($x){$this->x=$x;return $this->x;}} $a=new A;
var_dump(isset($a->x),empty($a->y),$a->x??8);try{echo $a->x;}catch(Error $e){echo $e->getMessage(),"\n";} echo $a->init(9),"\n"; $a->y=null; var_dump($a->y,isset($a->y)); unset($a->x); var_dump(isset($a->x));
