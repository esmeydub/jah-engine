<?php
function marker(): void {}
class C {
    public static function run(): void {}
    public function work(): void {}
}
function accept(callable $value): bool { return true; }
$object = new C();
var_dump(accept("marker"), accept("strlen"), accept("C::run"));
var_dump(accept(["C", "run"]), accept([$object, "work"]));
