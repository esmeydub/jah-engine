<?php
$v=10; $f=function($x=2) use(&$v){$v=$v+$x;return $v;}; echo $f(), '|', call_user_func_array($f,['x'=>3]), '|', $v;
