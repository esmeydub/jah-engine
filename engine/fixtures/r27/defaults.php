<?php
function f($a=<<<E
  alpha
  E, $b=<<<'E'
  $a
  E) { echo $a, "|", $b, "\n"; }
class C { public $s=<<<E
  property
  E; }
f();f("override");$c=new C;echo $c->s,"\n";
