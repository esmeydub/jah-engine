<?php $x=42; $f=fn()=>fn()=>fn()=>$x; $g=$f(); $h=$g(); echo $h();
