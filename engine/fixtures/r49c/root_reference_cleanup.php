<?php $a=[10];$t=&$a;$r=&$a[0];print_r($t);unset($r);$b=$a;$b[0]=50;echo $a[0],":",$b[0],":",$t[0];
