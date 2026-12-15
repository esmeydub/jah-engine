<?php
class A { private static function hidden($x) { return $x; } }
function side() { echo 'ARGUMENT'; return 1; }
try { A::hidden(side()); } catch (Error $e) { echo $e->getMessage(), "
"; }
echo "after
";
