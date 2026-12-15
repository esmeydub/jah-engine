<?php
function f($a=true?7:1/0,$b=false?1/0:8,$c=5?:1/0,$d='0'?:9,$e=null??11,$f=0??1/0,$g=null??null??12,$h=true?(false?1:2):3){var_dump($a,$b,$c,$d,$e,$f,$g,$h);}
f();
