<?php
class A { private function f() { return 'A'; } }
class B extends A { protected function f() { return 'B'; } }
$b = new B;
try { $b->f(); } catch (Throwable $e) { echo $e->getMessage(), "
"; }
