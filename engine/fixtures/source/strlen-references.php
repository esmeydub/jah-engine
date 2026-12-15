<?php
$a = ["a\0b", "abc"];
$ref = &$a[0];
echo strlen($ref);
$ref = "1234";
return strlen($a[0]);
