<?php
class Base46 { public static function run($v=10) { return $v; } }
class Child46 extends Base46 { public static function run($v=20) { return $v; } }
class Inherit46 extends Base46 {}
echo call_user_func('Child46::run'), '|', call_user_func_array(['Inherit46','run'], []), '|', call_user_func_array(['Child46','run'], ['v'=>30]);
