<?php
function f($a=1<<4,$b=32>>3,$c=6&3,$d=6|3,$e=6^3,$f=~0,$g=~"A"){var_dump($a,$b,$c,$d,$e,$f,bin2hex($g));}
f();
