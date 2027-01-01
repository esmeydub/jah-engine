<?php
final class MeterDebit { public function apply(&$units) { $units -= 12; } }
final class MeterCredit { public function apply(&$units) { $units += 17; } }
function publishedReadings($debit, $credit) {
    for ($hour = 0; $hour < 780; ++$hour) {
        yield $credit;
        yield $debit;
        if ($hour % 5 === 0) yield $credit;
    }
}
$units = 44;
foreach (publishedReadings(new MeterDebit(), new MeterCredit()) as $reading) $reading->apply($units);
echo $units;
