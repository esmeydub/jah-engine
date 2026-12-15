<?php
namespace {
    function plus($x) { return $x + 10; }
}
namespace Local {
    function run($x) { return plus($x); }
    echo run(5), '|', \plus(6), '|', \PHP_INT_SIZE, '|', PHP_INT_SIZE, '|', strlen('foo'), '|', \strlen('foo'), "\n";
}
