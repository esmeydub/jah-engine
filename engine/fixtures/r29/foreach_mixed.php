<?php
$a=[1,2];foreach($a as &$v): $v++; endforeach;
unset($v);
foreach($a as $x): echo $x; endforeach;
