<?php
class Base46 { public function run($a=10,$b=1){return $a+$b;} }
class Child46 extends Base46 { public function run($a=20,$b=2){return $a+$b;} }
$a=new Base46(); $b=new Child46(); echo call_user_func([$a,'run']), '|', call_user_func([$b,'run']), '|', call_user_func_array([$b,'run'],['b'=>5]);
