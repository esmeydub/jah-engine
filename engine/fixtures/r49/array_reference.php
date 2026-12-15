<?php
$v=5;$a=['key'=>1];$a['key']=&$v;print_r($a);$v=8;echo print_r($a,true);echo $v;
