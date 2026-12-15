<?php
namespace Source { const LEFT = 6, RIGHT = 7; function add($a, $b) { return $a + $b; } }
namespace Destination {
    use Source\{const LEFT as L, const RIGHT as R, function add as sum};
    echo L, '|', R, '|', sum(L, R), "\n";
}
