<?php
final class ReceiveStock {
    public function record(&$balance) { $balance += 11; }
}
final class ShipStock {
    public function record(&$balance) { $balance -= 3; }
}
final class AdjustStock {
    public function record(&$balance) { $balance += 2; }
}
function inventoryEvents($receive, $ship, $adjust) {
    for ($batch = 0; $batch < 700; ++$batch) {
        yield $receive;
        yield $ship;
        yield $adjust;
    }
}
$quantity = 20;
foreach (inventoryEvents(new ReceiveStock(), new ShipStock(), new AdjustStock()) as $event) {
    $event->record($quantity);
}
echo $quantity;
