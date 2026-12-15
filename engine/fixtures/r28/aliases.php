<?php
$o=new stdClass();$o->p=4;$r=&$o;
var_dump($r?->p);$o=null;var_dump($r?->p);
$a=new stdClass();$b=null;$a->x=&$b;var_dump($a?->x?->p);
$c=new stdClass();$c->p=6;$b=$c;var_dump($a?->x?->p);
