<?php
$x="replaced";
$a=<<<'RAW'
$x {$x} \n \\ \' \" ${x}
RAW;
echo $a,"\n";
