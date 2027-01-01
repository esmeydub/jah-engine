<?php
$readings = range(0, 1023);
$total = 0;
for ($i = 0; $i < 28000; ++$i) {
    $total += $readings[($i * 73) % 1024];
}
echo $total;
