<?php
final class LoadedParcel {
    public function tally(&$units) { $units += 8; }
}
final class DeliveredParcel {
    public function tally(&$units) { $units -= 6; }
}
final class ReturnedParcel {
    public function tally(&$units) { $units += 2; }
}
function auditParcels($loaded, $delivered, $returned) {
    for ($day = 1; $day <= 780; ++$day) {
        yield $loaded;
        yield ($day % 5 === 0 ? $returned : $delivered);
        yield $delivered;
    }
}
$net = 100;
foreach (auditParcels(new LoadedParcel(), new DeliveredParcel(), new ReturnedParcel()) as $parcel) {
    $parcel->tally($net);
}
echo $net;
