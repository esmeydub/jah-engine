<?php
function marker($t,$v){echo $t;return $v;}
switch(marker("S",2)):
case marker("A",1): echo "bad";break;
case marker("B",2): echo "hit";
case marker("C",3): echo "fall";break;
default: echo "bad";
endswitch;
