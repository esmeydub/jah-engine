<?php
interface I {}
interface J {}
class Base {
    public function accept(I&J $value): int { return 1; }
}
class Child extends Base {
    public function accept(I $value): int { return 2; }
}
echo "linked\n";
