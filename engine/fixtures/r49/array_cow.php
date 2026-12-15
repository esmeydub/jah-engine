<?php
$a=[1,2,'nested'=>[3,4]];$b=$a;unset($b['nested'][0]);print_r($a);print_r($b);$s=print_r($a,true);$a['nested'][0]=99;echo $s;
