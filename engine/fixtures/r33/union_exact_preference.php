<?php
function show(int|float|string|bool $value): void { var_dump($value); }
show("12");
show(12);
show(12.5);
show(true);
