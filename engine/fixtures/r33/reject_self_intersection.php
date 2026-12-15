<?php
interface I {}
class A {
    public function accept(self&I $value): void {}
}
