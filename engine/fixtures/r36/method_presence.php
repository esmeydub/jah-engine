<?php
class Ancestor { private function secret() {} public function visible() {} }
class Child extends Ancestor { public static function work() {} }
var_dump(method_exists('Child', 'work'));
var_dump(method_exists('Child', 'visible'));
var_dump(method_exists('Child', 'secret'));
var_dump(method_exists(new Child(), 'work'));
var_dump(method_exists(new Child(), 'secret'));
var_dump(method_exists('Child', 'missing'));
var_dump(method_exists('nope', 'work'));
var_dump(method_exists('stdClass', 'work'));
