<?php
function increment($x) { return $x + 1; }
$s = 0;
for ($i = 0; $i < 50000; $i++) { $s = increment($s); }
echo $s;
