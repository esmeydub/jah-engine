<?php
namespace Library;
class Box {
    public $v = 7;
    public function value() { return $this->v; }
    public static function kind() { return 'base'; }
}
namespace App;
use Library\Box as Imported;
class Child extends Imported {
    public $v = 9;
}
$b = new Imported;
$c = new Child;
echo $b->value(), '|', $c->value(), '|', Imported::kind(), '|', Child::kind(), "\n";
echo get_class($b), '|', get_debug_type($c), '|', Imported::class, '|', Child::class, "\n";
var_dump($c instanceof Imported, $b instanceof Child, $b instanceof \Library\Box);
