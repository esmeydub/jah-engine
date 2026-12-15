<?php
function keep(mixed $value): mixed { return $value; }
$object = new stdClass();
$object->value = 7;
var_dump(keep(null), keep(false), keep(4), keep(2.5), keep("x"));
var_dump(keep([1, 2]) === [1, 2]);
var_dump(keep($object) === $object);
