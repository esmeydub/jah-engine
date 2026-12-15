<?php
namespace Alpha\Tools;
function value($x = __NAMESPACE__) { return $x; }
function strlen($s) { return 42; }
function count($a) { return 99; }
echo value(), '|', strlen('abc'), '|', \strlen('abc'), '|', namespace\value('explicit'), '|', count(0), '|', \count([1,2]), '|', __NAMESPACE__, "\n";
