<?php
class A {
    protected static function ma() { return 'A'; }
    private static function mp() { return 'private'; }
}
class B1 extends A {
    protected static function ma() { return 'B1'; }
    protected static function mp() { return 'B1-private-origin'; }
    protected static function mb() { return 'new'; }
}
class B2 extends A {
    static function run() {
        echo A::ma(), "
";
        try { A::mp(); } catch (Throwable $e) { echo $e->getMessage(), "
"; }
        echo B1::ma(), "
";
        try { B1::mp(); } catch (Throwable $e) { echo $e->getMessage(), "
"; }
        try { B1::mb(); } catch (Throwable $e) { echo $e->getMessage(), "
"; }
    }
}
B2::run();
