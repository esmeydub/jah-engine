<?php
class A{private function step($n){if($n<=0){return 0;}return $n+$this->step($n-1);} public function sum($n){return $this->step($n);}} $a=new A;echo $a->sum(5);
