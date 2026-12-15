<?php
$a=<<<E
abc\
E;
$b=<<<'E'
abc\
E;
$x="A";
$c=<<<E
$x\
E;
echo bin2hex($a),"|",bin2hex($b),"|",bin2hex($c),"\n";
