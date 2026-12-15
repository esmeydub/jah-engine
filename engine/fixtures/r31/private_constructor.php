<?php
class A {private $x;private function __construct($n){$this->x=$n;}public static function make($n){return new A($n);} public function x(){return $this->x;}}
function side(){echo "SIDE";return 2;} try{$a=new A(side());}catch(Error $e){echo $e->getMessage(),"\n";} $a=A::make(3);echo $a->x();
