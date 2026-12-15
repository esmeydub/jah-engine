<?php
function change(array $values): array { $values[0] = 9; return $values; }
$original = [1, 2];
$changed = change($original);
var_dump($original[0], $changed[0], $original[1], $changed[1]);
