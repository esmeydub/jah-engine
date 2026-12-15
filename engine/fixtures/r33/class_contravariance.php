<?php
class A {}
class B extends A {}
class Base {
    public function accept(B $value): int { return 1; }
}
class Child extends Base {
    public function accept(A $value): int { return 2; }
}
echo "linked\n";
