<?php
function bump(&$x) { $x++; }
$s = 0;
for ($i = 0; $i < 30000; $i++) { bump($s); }
echo $s;
