<?php
$x = 0;
$r = print $x = 7;
echo ":", $r, ":", $x, ":";
$a = print "A" and print "B";
echo ":", $a, ":";
print false ? "X" : "C";
$skip = false && print "bad";
$skip = true || print "bad";
$b = (print "D" or print "bad");
echo ":", (int) $b;
return $r;
