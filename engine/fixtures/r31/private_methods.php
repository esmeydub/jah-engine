<?php
class A {private function hidden($x){return $x+1;} public function expose($x){return $this->hidden($x);}}
function side(){echo "SIDE";return 5;} $a=new A; echo $a->expose(3),"\n"; try{$a->hidden(side());}catch(Error $e){echo $e->getMessage();}
