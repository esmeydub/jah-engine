<?php
$x="world";$a=["name"=>"PHP",0=>42];
$s=<<<E
  Hello {$x}!
  $a[name]:$a[0]
  \$x
  E;
echo $s,"\n";
