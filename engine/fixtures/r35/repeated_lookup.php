<?php
class A {}
interface I {}
function f() { return 1; }
for ($i = 0; $i < 3; ++$i) {
  var_dump(class_exists('a'));
  var_dump(interface_exists('i'));
  var_dump(function_exists('f'));
}
