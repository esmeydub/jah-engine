<?php
class A{public int $x; public ?string $y=null;} $a=new A;$b=new A;var_dump($a==$b,$a===$b);$a->x=1;var_dump($a==$b);$b->x=1;var_dump($a==$b);
