<?php
$name = 'FIRST';
define($name, ($name = 'SECOND'));
echo FIRST, '|', $name, "\n";
var_dump(defined('SECOND'));
