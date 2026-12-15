<?php
class Box48{public $v=40;public function make(){return fn(int ...$r):int=>$this->v+count($r);}}$o=new Box48();$f=$o->make();unset($o);echo $f(1,2),'|',call_user_func_array($f,['z'=>9]);
