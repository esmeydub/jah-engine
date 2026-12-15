<?php
$f=function(int $n):int {echo 'body';return $n;}; try {$f([]);} catch (\TypeError $e) {echo $e->getMessage();}
