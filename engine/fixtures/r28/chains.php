<?php
$a=new stdClass();$b=new stdClass();$b->c=3;$a->b=$b;$n=null;
var_dump($a?->b->c,$n?->b->c,$a->b?->c,$a?->b?->c);
