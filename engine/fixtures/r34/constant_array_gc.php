<?php
const KEEP = ['row' => [8, 13]];
for ($i = 0; $i < 70000; $i++) { $cycle = new stdClass; $cycle->next = $cycle; }
$copy = KEEP;
$copy['row'][0] = 21;
echo KEEP['row'][0], '|', KEEP['row'][1], '|', $copy['row'][0], "\n";
return [$i, KEEP['row'][0], $copy['row'][0]];
