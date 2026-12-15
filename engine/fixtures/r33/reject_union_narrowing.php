<?php
class Base {
    public function accept(int|float $value): void {}
}
class Child extends Base {
    public function accept(int $value): void {}
}
