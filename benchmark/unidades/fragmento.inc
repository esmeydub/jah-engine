<?php
$cost = $i * 3;
if ($i % 2 == 0) {
    $cost += 2;
} else {
    $cost += 1;
}
return $cost;
