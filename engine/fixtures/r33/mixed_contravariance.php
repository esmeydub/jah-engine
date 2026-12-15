<?php
class Base {
    public function accept(int $value): mixed { return $value; }
}
class Child extends Base {
    public function accept(mixed $value): mixed { return $value; }
}
$child = new Child();
var_dump($child->accept(9), $child->accept("wider"));
