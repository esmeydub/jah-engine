<?php
class Base {public $a=(2+3)*4,$b='A'.'B';}
class Child extends Base {public $a=7*3;}
$x=new Child;$y=new Child;$z=new Base;$x->b='changed';echo $x->a,'|',$x->b,'|',$y->b,'|',$z->a,"\n";
