<?php
class A {public int $x=2+3; public float $f=2; public ?string $s=null; public bool $b=false;} $a=new A;
var_dump($a->x,$a->f,$a->s,$a->b); $a->x="42"; $a->s=12; $a->b=1; var_dump($a->x,$a->s,$a->b,($a->x="8"));
