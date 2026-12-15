<?php
function k(){echo 'K';return 0;}
$o=new stdClass();$o->data=[7];$n=null;
var_dump($o?->data[k()],$n?->data[k()]);
