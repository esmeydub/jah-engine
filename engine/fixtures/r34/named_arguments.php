<?php
function mark($label, $value) { echo $label; return $value; }
define(value: mark('V', 27), constant_name: mark('N', 'NAMED'), case_insensitive: false);
echo '|', constant(name: 'NAMED'), '|';
var_dump(defined(constant_name: 'NAMED'));
