<?php
$input = ['row' => [2, 3]];
define('SNAPSHOT', $input);
$input['row'][0] = 99;
echo SNAPSHOT['row'][0], '|', $input['row'][0], "\n";
