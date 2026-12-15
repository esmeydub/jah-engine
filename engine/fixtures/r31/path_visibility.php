<?php
class A{private $s='abc';public function value(){return $this->s;}}$a=new A;try{$a->s[0]='z';}catch(Error $e){echo $e->getMessage(),"\n";}echo $a->value();
