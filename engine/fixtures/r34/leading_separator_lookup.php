<?php
define('TOP', 5);
define('Region\PART', 9);
echo constant('\TOP'), '|', constant('\Region\PART'), "\n";
var_dump(defined('\TOP'), defined('\Region\PART'));
