<?php
namespace Vendor\Lib {
    function answer($x=4) { return $x + 10; }
}
namespace Other {
    use function Vendor\Lib\answer as localAnswer;
    use Vendor\Lib as Alias;
    use function strlen as length;
    echo localAnswer(), '|', Alias\answer(9), '|', length('abcd'), '|', \Vendor\Lib\answer(1), "\n";
}
namespace {
    function root($x) { return $x + 2; }
    echo root(3), '|', \Vendor\Lib\answer(), '|', __NAMESPACE__, "\n";
}
