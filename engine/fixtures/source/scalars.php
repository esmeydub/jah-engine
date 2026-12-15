<?php
// Scalar literals and operator precedence.
$a = 2 + 3 * 4;
$b = (2 + 3) * 4;
$c = -7 % 3;
if ($a === 14) { echo 'ok:'; } else { echo 'bad:'; }
echo $b, ':', $c, ':', true, false, null;
return 9223372036854775807 + 1;
