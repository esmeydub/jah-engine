<?php
function bytes($s="\x00"."\xff".'a'){$s.='z';return $s;}
echo bin2hex(bytes()),'|',bin2hex(bytes()),'|',bin2hex(bytes('x')),"\n";
