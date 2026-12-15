<?php
class Box47 { public $v=42; public function make(){return function(?self $other=null):int { if ($other===null) {return $this->v;} return $other->v; };} } $o=new Box47(); $f=$o->make(); $b=new Box47(); $b->v=9; unset($o); echo $f(), '|', $f($b);
