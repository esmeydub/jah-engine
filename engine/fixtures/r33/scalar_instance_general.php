<?php
class C {
    public function unionValue(int|string $value): int|string { return $value; }
    public function mixedValue(mixed $value): mixed { return $value; }
}
$object = new C();
var_dump($object->unionValue("x"), $object->mixedValue(3));
