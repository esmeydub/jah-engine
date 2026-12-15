<?php function counter($n) {return function() use(&$n){$n=$n+1;return $n;};} $a=counter(4);echo $a();echo ":";echo $a();
