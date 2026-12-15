<?php
function first($a) { return $a; }
function second($a) { return $a . '!'; }
$name='first';
$result=call_user_func($name, call_user_func('second', 'ok'));
echo $result, "\n";
$target='second';
echo $target('nested'), "\n";
