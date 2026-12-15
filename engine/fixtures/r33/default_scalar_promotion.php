<?php
function show(float|string $value = 3, ?array $other = null): void {
    var_dump($value, $other);
}
show();
