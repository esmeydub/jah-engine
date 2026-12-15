<?php
namespace First;
function sum($x) { return $x + 1; }
echo \Second\sum(5), '|', sum(5), "\n";
namespace Second;
function sum($x) { return $x + 2; }
echo sum(5), '|', \First\sum(5), '|', namespace\sum(1), '|', __NAMESPACE__, "\n";
