<?php
$o=new stdClass();$o->p=6;$n=null;
var_dump(($n?->x)===null,!($n?->x),($o?->p)+1);
var_dump(($n?->x??4)*2,($o?->p)?9:8,($n?->x)?9:8);
