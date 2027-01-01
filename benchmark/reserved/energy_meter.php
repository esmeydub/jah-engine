<?php
final class SolarInput {
    public function update(&$charge) { $charge += 9; }
}
final class GridInput {
    public function update(&$charge) { $charge += 4; }
}
final class MotorLoad {
    public function update(&$charge) { $charge -= 7; }
}
function meterReadings($solar, $grid, $motor) {
    for ($hour = 0; $hour < 620; ++$hour) {
        yield $solar;
        yield $motor;
        yield $grid;
        yield $motor;
    }
}
$charge = 2000;
foreach (meterReadings(new SolarInput(), new GridInput(), new MotorLoad()) as $reading) {
    $reading->update($charge);
}
echo $charge;
