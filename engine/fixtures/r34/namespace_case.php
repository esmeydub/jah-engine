<?php
define('First\Second\Value', 21);
echo FIRST\second\Value, '|', first\SECOND\Value, '|', constant('FIRST\SECOND\Value'), "\n";
var_dump(defined('first\second\value'));
