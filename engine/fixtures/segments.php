<?php
$a=range(0,512); $b=$a; $b[256]=-1;
echo "$a[256]:$b[256]:",count($b),"\n";
unset($b[512]); $b[]=42; echo array_key_last($b),"\n";
$b['x']=7; unset($b[0]); $b[0]=8;
$keys=array_keys($b); foreach ([0,255,256,count($b)-3,count($b)-2,count($b)-1] as $i) { $k=$keys[$i]; echo (is_int($k)?'i:':'s:'),$k,'=',$b[$k],"\n"; }
echo 'original:',count($a),':',$a[0],"\n";
