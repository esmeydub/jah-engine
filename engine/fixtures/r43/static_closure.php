<?php
$v=4; $a=static fn($x)=>$x+$v; $b=static function($x) use($v) { return $x+$v; }; echo $a(3); echo $b(3);
