<?php
function keep(?array $value): ?array { return $value; }
var_dump(keep(null));
var_dump(keep([1, 2]) === [1, 2]);
