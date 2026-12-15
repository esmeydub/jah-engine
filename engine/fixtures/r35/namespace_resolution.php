<?php
namespace First;
class Service {}
interface Contract {}
function task() { return 1; }
var_dump(class_exists('First\\Service'));
var_dump(interface_exists('First\\Contract'));
var_dump(function_exists('First\\task'));
var_dump(class_exists('Service'));
var_dump(interface_exists('Contract'));
var_dump(function_exists('task'));
