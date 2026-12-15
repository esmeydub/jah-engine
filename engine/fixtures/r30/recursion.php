<?php
function steps($n,$step=1+1){if($n<1){return 0;}return 1+steps($n-$step);}
echo steps(10),'|',steps(9,3),"\n";
