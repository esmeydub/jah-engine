<?php
class A {
    private function value() { return 'A'; }
    function fromA() { return $this->value(); }
}
class B extends A {
    private function value() { return 'B'; }
    function fromB() { return $this->value(); }
}
$b = new B; echo $b->fromA(), '|', $b->fromB(), "
";
