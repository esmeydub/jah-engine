<?php
class C {public $p=5;public function f(){return $this?->p;}}
$o=new C();var_dump($o?->f());
