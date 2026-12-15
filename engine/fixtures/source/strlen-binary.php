<?php
$s = "A\0B";
$copy = $s;
$copy[3] = "Z";
echo StrLen($s), ":", strlen($copy), ":", strlen(string: "ñ",), ":", strlen("");
return strlen($s . $copy);
