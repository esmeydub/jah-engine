<?php
class A {}
class B extends A {}
class Base {
    public function accept(A $value): void {}
}
class Child extends Base {
    public function accept(B $value): void {}
}
