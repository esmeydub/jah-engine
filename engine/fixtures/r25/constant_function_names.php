<?php
namespace App;
use const PHP_INT_SIZE as Check;
function Check($Check=Check){return $Check+1;}
echo Check,'|',Check(),'|',Check(Check:5),"\n";
