<?php
$original = 'abc';
define('TEXT_COPY', $original);
$original[0] = 'z';
$copy = TEXT_COPY;
$copy[1] = 'y';
echo TEXT_COPY, '|', $original, '|', $copy, "\n";
