<?php
class Counter { public int $value = 0; }
$c = new Counter();
for ($i = 0; $i < 30000; $i++) { $c->value = $c->value + 1; }
echo $c->value;
