<?php
class Base {
    public function accept(mixed $value): void {}
}
class Child extends Base {
    public function accept(bool $value): void {}
}
