<?php
function keep(?object $value): ?object { return $value; }
$object = new stdClass();
var_dump(keep(null));
var_dump(keep($object) === $object);
