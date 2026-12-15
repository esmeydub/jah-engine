<?php
function f($n){[$a,$b]=[$n,$n+1];return $a*10+$b;}
function g($n){return [$n,$n+1];}
[$x,$y]=g(7);echo f(2),':',f(3),':',$x,':',$y;
