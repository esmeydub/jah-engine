<?php
function mark($n) { echo "argument:", $n, "\n"; return $n; }
$n = 1;
$output = var_dump($n, $n = mark(9), $n);
echo "final:", $n;
return $output;
