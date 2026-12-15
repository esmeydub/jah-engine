<?php $x=6; $f=fn($y)=>function($z) use($x,$y){return $x+$y+$z;}; $g=$f(9); echo $g(27);
