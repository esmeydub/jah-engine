<?php
function install($value) { return define('FROM_FUNCTION', $value); }
var_dump(install(23));
echo FROM_FUNCTION, "\n";
