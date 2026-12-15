<?php
class A{public int $x=1;public ?int $y=null;} $a=new A;var_dump($a->x="8",$a->x+=2,++$a->x,$a->x++,$a->x);var_dump($a->y??="9",$a->y??=1,$a->y);
