<?php
trait Calculation {
    public function add(&$total, $x, $weight = 2, $offset = 1) {
        $total += $x * $weight + $offset;
    }
}
class Counter { use Calculation; }
$counter = new Counter();
$total = 0;
for ($i = 0; $i < 2000; $i++) {
    $counter->add($total, $i);
}
echo $total;
