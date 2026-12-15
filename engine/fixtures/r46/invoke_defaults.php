<?php
class Invoke46 { public function __invoke($n=38){return $n+4;} }
$o=new Invoke46(); echo $o(), '|', call_user_func($o,1), '|', call_user_func_array($o,[]);
