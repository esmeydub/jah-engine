<?php
function keep(object $value): object { return $value; }
$object = new stdClass();
$object->value = 7;
$result = keep($object);
var_dump($result === $object, $result->value);
