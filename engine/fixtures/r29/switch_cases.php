<?php
$x=0;
switch(1):
case 1; $x+=1;
case 2: $x+=2;
default; $x+=4;
endswitch;
echo $x;
switch(4):
case 1: echo "bad";break;
default: echo "D";
case 3; echo "C";break;
endswitch;
switch(3){;case 3; echo "B";break;default;echo "bad";}
