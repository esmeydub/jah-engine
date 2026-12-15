<?php
function f($a=PHP_INT_MAX+1,$b=PHP_INT_MIN/(-1),$c=-0.0,$d=null??false,$e=1 . 2){var_dump(is_float($a),is_float($b),$c,$d,$e);}
f();
