<?php
namespace A;
interface Contract {}
class Base {}
class Child extends Base implements Contract {}
function helper($a = 1) { return $a; }
var_dump(class_exists('A\\Base'));
var_dump(class_exists('\\A\\Child', false));
var_dump(interface_exists('A\\Contract'));
var_dump(interface_exists('A\\Base'));
var_dump(class_exists('A\\Contract'));
var_dump(function_exists('A\\helper'));
var_dump(function_exists('\\A\\helper'));
var_dump(function_exists('A\\missing'));
var_dump(class_exists('stdCLASS'));
var_dump(interface_exists('Throwable'));
var_dump(class_exists('TypeError'));
var_dump(is_iterable([1, 2]));
var_dump(is_countable([1, 2]));
var_dump(is_countable('text'));
