<?php
class T {public int $x=5; public ?string $name="a";} $t=new T; try{$t->x=[];}catch(TypeError $e){echo $e->getMessage(),"\n";} echo $t->x,"\n"; try{$t->x=null;}catch(TypeError $e){echo $e->getMessage(),"\n";} $t->name=null;var_dump($t->name,$t->x);
