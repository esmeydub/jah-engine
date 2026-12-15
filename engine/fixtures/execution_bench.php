<?php
$n=(int)($argv[1]??0);
if ($n<1 || $n>262144) exit(2);
$t=hrtime(true); $s=0;
for ($i=0;$i<$n;$i++) $s+=$i;
$ns=hrtime(true)-$t;
if ($s!==intdiv($n*($n-1),2)) exit(3);
echo "$n,$ns,$s\n";
