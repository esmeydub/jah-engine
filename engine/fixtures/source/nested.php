<?php
$i = 0;
$s = 0;
while ($i < 12) {
    if ($i % 2 === 0) {
        $s = $s + $i;
    } else {
        $s = $s - 1;
    }
    $i = $i + 1;
}
echo $s;
return $s;
