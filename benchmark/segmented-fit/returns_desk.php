<?php
final class StockReceipt { public function book(&$pieces) { $pieces += 8; } }
final class StockDispatch { public function book(&$pieces) { $pieces -= 6; } }
final class StockReturn { public function book(&$pieces) { $pieces += 2; } }
function dockEvents($receipt, $dispatch, $returned) {
    for ($shift = 0; $shift < 700; ++$shift) {
        yield $receipt;
        yield $dispatch;
        yield ($shift & 1) ? $dispatch : $returned;
    }
}
$pieces = 100;
foreach (dockEvents(new StockReceipt(), new StockDispatch(), new StockReturn()) as $event) {
    $event->book($pieces);
}
echo $pieces;
