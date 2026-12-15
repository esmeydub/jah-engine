<?php
$a = <<<TEXT
hello
world
TEXT;
$b = <<<"TEXT"
second
TEXT;
echo $a, "|", $b, "\n";
