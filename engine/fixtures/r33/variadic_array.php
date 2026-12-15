<?php
function sizes(array ...$values): void {
    foreach ($values as $value) { echo count($value), "\n"; }
}
sizes([1, 2], [], [3]);
sizes();
