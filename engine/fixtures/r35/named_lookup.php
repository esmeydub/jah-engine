<?php
interface Api {}
class A implements Api {}
function run(int $x = 1) { return $x; }
var_dump(class_exists(autoload: false, class: 'A'));
var_dump(interface_exists(interface: 'Api', autoload: false));
var_dump(function_exists(function: 'run'));
var_dump(class_exists(class: 'missing', autoload: false));
var_dump(is_iterable([]), is_countable([]));
