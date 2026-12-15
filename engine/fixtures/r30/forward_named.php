<?php
function mark(){echo 'M';return 11;}
show(c:mark(),a:2);
show();
function show($a=2*3,$b=1+4,$c=12-3){echo $a,'|',$b,'|',$c,"\n";}
