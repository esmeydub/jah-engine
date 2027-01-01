<?php
final class PumpRun { public function adjust(&$litres) { $litres += 23; } }
final class ValveOutlet { public function adjust(&$litres) { $litres -= 6; } }
function irrigationCommands($pump, $outlet) {
    for ($plot = 0; $plot < 920; ++$plot) {
        yield $pump;
        yield $outlet;
        if ($plot % 3 === 0) yield $outlet;
    }
}
$litres = 80;
foreach (irrigationCommands(new PumpRun(), new ValveOutlet()) as $command) {
    $command->adjust($litres);
}
echo $litres;
