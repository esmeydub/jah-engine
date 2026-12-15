<?php
class Vault {private $x=4;protected $y=7;public function bump($n){$this->x+=$n;return $this->x;} public function internal(){return isset($this->x);}}
class Child extends Vault {public function y(){return $this->y;}}
$a=new Child; var_dump($a->bump(2),$a->internal(),$a->y(),isset($a->x),empty($a->y));
$base=new Vault;try {echo $base->x;} catch(Error $e){echo $e->getMessage(),"\n";} try{$a->y=100;}catch(Error $e){echo $e->getMessage(),"\n";} echo $a->y();
