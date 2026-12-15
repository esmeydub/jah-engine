<?php $x=5; $f=fn()=>fn()=>$x; $g=$f(); $x=99; echo $g();
