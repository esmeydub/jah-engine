<?php
$keys = ['name', 'sku', 'zone', 'shipment_reference', 'primary_facility', 'ready'];
$state = ['name' => 0, 'sku' => 0, 'zone' => 0, 'shipment_reference' => 0, 'primary_facility' => 0, 'ready' => 0];
for ($i = 0; $i < 30000; ++$i) {
    $state[$keys[$i % 6]] = $i;
}
echo $state['name'] + $state['sku'] + $state['zone'] + $state['shipment_reference'] + $state['primary_facility'] + $state['ready'];
