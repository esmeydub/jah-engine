<?php
final class CoolingCycle { public function accumulate(&$load) { $load += 19; } }
final class DefrostCycle { public function accumulate(&$load) { $load += 28; } }
final class OffPeakCredit { public function accumulate(&$load) { $load -= 7; } }
function refrigerationCycles($cool, $defrost, $credit) {
    for ($minute = 0; $minute < 960; ++$minute) {
        yield $cool;
        yield ($minute % 6 === 0) ? $defrost : $credit;
    }
}
$load = 0;
foreach (refrigerationCycles(new CoolingCycle(), new DefrostCycle(), new OffPeakCredit()) as $cycle) {
    $cycle->accumulate($load);
}
echo $load;
