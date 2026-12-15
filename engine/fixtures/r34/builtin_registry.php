<?php
var_dump(defined('PHP_INT_SIZE'), defined('E_WARNING'), defined('INI_ALL'), defined('true'), defined('NULL'));
echo constant('PHP_INT_SIZE'), '|', constant('E_WARNING'), '|', constant('INI_ALL'), '|';
var_dump(constant('true'), constant('NULL'));
