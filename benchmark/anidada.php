<?php
function innerStep($x) { return $x + 1; }
function outerStep($x) { return innerStep($x); }
$s = 0;
for ($i = 0; $i < 25000; $i++) { $s = outerStep($s); }
echo $s;
