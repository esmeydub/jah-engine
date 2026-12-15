<?php
$x="name";
$a=<<<DOC
\n\t\0\x41\101\u{80}\$x|"|\"|\q|\\|$x
DOC;
echo bin2hex($a),"\n";
