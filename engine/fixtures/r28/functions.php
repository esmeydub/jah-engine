<?php
function root($x){echo 'R';return $x;}
$o=new stdClass();$o->p=9;
var_dump(root($o)?->p,root(null)?->p);
