<?php
$min = -9223372036854775807 - 1;
echo strlen(false), ":", strlen(true), ":", strlen($min), ":", strlen(-3.5), ":", strlen(1.0e30);
return strlen(12345);
