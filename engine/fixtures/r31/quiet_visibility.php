<?php
class A{private $x=1;protected $y=2;} $a=new A;var_dump(isset($a->x),empty($a->y),$a->x??7,isset($a?->y),$a?->x??8);
