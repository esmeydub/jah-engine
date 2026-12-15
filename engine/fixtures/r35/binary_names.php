<?php
class One {}
var_dump(class_exists("One\\x00"));
var_dump(interface_exists("\\x00"));
var_dump(function_exists("\\x00"));
var_dump(class_exists(''));
var_dump(interface_exists(''));
var_dump(function_exists(''));
