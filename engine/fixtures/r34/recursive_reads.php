<?php
const STEP = 3;
function sum($n) { if ($n === 0) { return 0; } return STEP + sum($n - 1); }
echo sum(5), "\n";
