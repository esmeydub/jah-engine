<?php
abstract class Base {public $x=3; abstract public function value(int $n):int; public function base(){return $this->x;}}
final class Child extends Base {public function value(int $n):int{return $this->x+$n;}}
$c=new Child; echo $c->base(),':',$c->value(4);
