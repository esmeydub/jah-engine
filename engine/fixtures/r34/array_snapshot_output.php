<?php
const SOURCE = ['row' => [4, 5]];
$copy = SOURCE;
$copy['row'][1] = 77;
$dynamic = constant('SOURCE');
$dynamic['row'][0] = 66;
echo SOURCE['row'][0], SOURCE['row'][1], '|', $copy['row'][1], '|', $dynamic['row'][0], "\n";
