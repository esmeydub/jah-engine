<?php
function typed(int $a=2+3,float $b=2.0*2,bool $c=3>2,string $d='x'.'y',?int $e=null??5){var_dump($a,$b,$c,$d,$e);}
typed();typed(e:null);
