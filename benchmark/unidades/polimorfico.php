<?php
class SmallIncrement {
    function add(&$total) { $total += 1; }
}
class LargeIncrement {
    function add(&$total) { $total += 2; }
}
function receivers($a,$b) {
    for ($i = 0; $i < 2000; $i++) {
        yield $a;
        yield $b;
    }
}
$total = 0;
foreach (receivers(new SmallIncrement(), new LargeIncrement()) as $object) {
    $object->add($total);
}
echo $total;
