<?php $x=100; $f=fn($x)=>fn($x)=>$x+1; $g=$f(4); echo $g(41); echo $x;
