<?php
class Base {
    public function accept(int $value): int|string { return $value; }
}
class Child extends Base {
    public function accept(int|string $value): int|string { return $value; }
}
$child = new Child();
var_dump($child->accept(9), $child->accept("wider"));
