<?php
class A{private int $n;protected ?string $s=null;public function assign($n){$this->n=$n;return $this->n;}}class B extends A{public function name($s){$this->s=$s;return $this->s;}}$b=new B;var_dump($b->assign("4"),$b->name(5));$a=new A;try{$a->n=8;}catch(Error $e){echo $e->getMessage();}
