<?php
function obs($v) {
    if (is_float($v)) echo 'double:',bin2hex(pack('E',$v)),"\n";
    elseif (is_int($v)) echo 'integer:',$v,"\n";
    elseif (is_bool($v)) echo 'boolean:',(int)$v,"\n";
    elseif (is_null($v)) echo "NULL:null\n";
    elseif (is_string($v)) echo 'string:',strlen($v),':',bin2hex($v),"\n";
    else throw new RuntimeException('unsupported observation');
}
foreach ([['+',7,5],['-',-7,5],['*',-7,5],['+',PHP_INT_MAX,1],['-',PHP_INT_MIN,1],['*',PHP_INT_MAX,2],['/',6,3],['/',7,3],['/',PHP_INT_MIN,-1],['/',6.0,3],['/',1,-0.0],['%',-7,3],['%',PHP_INT_MIN,-1],['%',1,0],['===',1,1.0],['===',-0.0,0.0],['===',null,null],['===',true,1],['===',"\0\xff","\0\xff"],['.',"\0\xff","A\x80"],['<',-4,-3.5]] as [$op,$a,$b]) {
    try { obs(match($op) {'+'=>$a+$b,'-'=>$a-$b,'*'=>$a*$b,'/'=>$a/$b,'%'=>$a%$b,'==='=>$a===$b,'.'=>$a.$b,'<'=>$a<$b}); }
    catch (DivisionByZeroError $e) { echo "DivisionByZeroError\n"; }
}
$x='0'; $r=9; if ($x) $r=10; obs($r);
$s=0; for ($i=0;$i<1000;$i++) $s+=$i; obs($s);
