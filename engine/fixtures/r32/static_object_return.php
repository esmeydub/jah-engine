<?php
interface I {}
class Item implements I { public $n = 7; }
class A { static function f(): I { return new Item; } }
class B extends A { static function f(): Item { return new Item; } }
$item = B::f(); var_dump($item instanceof I); echo $item->n, "
";
