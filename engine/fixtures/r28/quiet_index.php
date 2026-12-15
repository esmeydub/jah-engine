<?php
function k(){echo 'K';return 0;}
$o=new stdClass();$o->a=[3];$n=null;
var_dump(isset($n?->a[k()]),empty($n?->a[k()]),$n?->a[k()]??8);
var_dump(isset($o?->a[k()]),empty($o?->a[k()]),$o?->a[k()]??8);
