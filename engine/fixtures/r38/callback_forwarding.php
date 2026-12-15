<?php
function add($a, $b) { return $a + $b; }
function multiply($a, $b) { return $a * $b; }
$cb='add';
echo call_user_func($cb, 2, 4), "\n";
$cb='multiply';
echo call_user_func($cb, 2, 4), "\n";
echo call_user_func('add', 0, 0), "\n";
