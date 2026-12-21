<?php
trait Totals {
    public function sum($n) {
        $total = 0;
        for ($i = 0; $i < $n; $i++) {
            $total += ($i * 3 + 2) - ($i + 1);
        }
        return $total;
    }
}
class Series { use Totals; }
$series = new Series();
echo $series->sum(4000);
