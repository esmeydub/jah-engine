<?php
$s = 'a\\b\'c\q';
$t = $s . 'x';
if ('0') { echo 'bad'; } else { echo $t; }
return $s;
