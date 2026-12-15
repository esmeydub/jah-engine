<?php $v=3; $b=function() use(&$v){$v=$v+7;}; $a=function() use(&$v){return $v;}; $b(); echo $a(); echo ":"; echo $v;
