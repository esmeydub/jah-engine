<?php
namespace App;
use const PHP_INT_SIZE as Size, PHP_INT_MAX as LIMIT;
use const PHP_INT_MIN as size;
use const PHP_EOL as NL;
function defaults($a=Size,$b=NL){echo $a,'|',$b;}
echo Size,'|',size,'|',LIMIT,NL;
defaults();
echo \PHP_INT_SIZE,NL;
