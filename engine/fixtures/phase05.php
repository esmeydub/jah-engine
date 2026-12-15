<?php
function emit_array(array $a): void {
    foreach($a as $k=>$v) echo (is_int($k)?"i:$k":"s:".bin2hex($k)),"=",$v,"\n";
    echo "--\n";
}
$a=[10,20,30];$b=$a;$b[0]=99;$b["x"]=7;unset($b[1]);$b[1]=8;$b[]=9;
emit_array($a);emit_array($b);
$c=[];foreach(["0","-0","01","+1","-4","\x00\xff", "9223372036854775808"] as $k){$c[$k]=42;} $c[]=43;emit_array($c);
$d=[];$d[-4]=1;$d[]=2;emit_array($d);
$s="\x00\xffA";$t=$s;$t[2]='Z';$t.='!';echo bin2hex($s),"\n",bin2hex($t),"\n";
$x=[[1]];$y=$x;$y[0][0]=2;echo $x[0][0],":",$y[0][0],"\n";
