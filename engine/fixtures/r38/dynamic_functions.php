<?php
function greeting($name) { return "Hello " . $name; }
function plus($a,$b) { return $a+$b; }
$name='greeting';
echo $name('Ada'), "\n";
$name='plus';
echo $name(3,4), "\n";
