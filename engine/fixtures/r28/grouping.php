<?php
function keyx(){echo 'K';return 0;}
$o=new stdClass();$o->p=9;$n=null;
var_dump((($n?->p))->q[keyx()]);
var_dump(($n?->p??$o)->p,($n?->p)??8,($o?->p));
