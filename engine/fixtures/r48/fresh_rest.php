<?php
$f=function(...$r):int{$r[]=5;return count($r);};echo $f(),'|',$f(1),'|',$f();
