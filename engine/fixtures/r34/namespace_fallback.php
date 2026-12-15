<?php
namespace Sample;
function read_value() { return SHARED; }
define('SHARED', 11);
echo read_value(), '|', SHARED, "\n";
