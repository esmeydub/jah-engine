<?php
class Utility {
    public static function update(array $values, object $object): object {
        $object->value = count($values);
        return $object;
    }
}
$object = new stdClass();
$result = Utility::update([1, 2, 3], $object);
var_dump($result === $object, $object->value);
