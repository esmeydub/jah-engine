<?php
$f=fn(?int $x=null, int $y=42):int=>($x ?? $y); echo $f(), '|', $f('5'), '|', call_user_func_array($f,['y'=>7]);
