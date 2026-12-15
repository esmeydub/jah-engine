<?php
class A{private $x=7;public function value(){return $this->x;}} $a=new A;$v=99;try{$r=&$a->x;}catch(Error $e){echo $e->getMessage(),"\n";}try{$a->x=&$v;}catch(Error $e){echo $e->getMessage(),"\n";}echo $a->value(),':',$v;
