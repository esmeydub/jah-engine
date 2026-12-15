<?php
function arraySize(iterable $value): int { return count($value); }
var_dump(arraySize([1, 2]), arraySize([]));
