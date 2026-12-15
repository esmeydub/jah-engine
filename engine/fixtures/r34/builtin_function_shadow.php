<?php
namespace Local;
function define($name, $value) { return $value + 1; }
echo define('unused', 8), "\n";
\define('REAL_GLOBAL', 12);
echo \constant('REAL_GLOBAL'), "\n";
