<?php
namespace Sample;
define('VALUE', 2);
const VALUE = 5;
echo VALUE, '|', namespace\VALUE, '|', \Sample\VALUE, '|', \VALUE, "\n";
