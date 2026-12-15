<?php
class Box46 { public $v=40; public function make(){return fn($x=2)=>$this->v+$x;} }
$o=new Box46(); $f=$o->make(); $o->v=41; unset($o); echo $f(), '|', call_user_func_array($f,['x'=>1]);
