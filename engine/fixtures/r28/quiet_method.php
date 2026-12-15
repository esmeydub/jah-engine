<?php
class C {public function f(){return null;}}
var_dump($u?->f()??8,isset($u?->f()->p),empty($u?->f()->p));
var_dump(isset($u?->p?->f()->q),empty($u?->p?->f()->q));
$o=new C();var_dump($o?->f()??9);
