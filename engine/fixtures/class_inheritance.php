<?php
function churn() {
    for ($i = 0; $i < 5000; ++$i) { $t = new stdClass(); }
    return 2;
}
class RootBox {
    public $value = 0, $label = "root";
    public function __construct(&$x) { $this->value = $x + churn(); ++$x; }
    public function add($n) { $this->value += $n; return $this->value; }
    public function label() { return $this->label; }
    public static function total($a, $b) { return $a + $b; }
    public static function __callStatic($name, $args) { return $name; }
}
class MidBox extends rootbox { public $label = "mid"; }
class LeafBox extends MidBox {
    public function label() { return "leaf:" . $this->label; }
}
$n = 5;
$root = new RootBox($n);
$mid = new MidBox($n);
$leaf = new LeafBox($n);
$alias =& $mid->value;
$alias = 20;
echo $n, "|", $root->add(1), "|", $mid->add(2), "|", $leaf->add(3), "|", $alias, "\n";
echo $root->label(), "|", $mid->label(), "|", $leaf->label(), "\n";
echo LeafBox::total(b: 9, a: 5), "|", LeafBox::missing(1), "\n";
$method = "ToTaL";
echo LeafBox::$method(2, 4), "\n";
class IndependentConstructor extends RootBox {
    public function __construct() { $this->value = 99; }
}
$replacement = new IndependentConstructor();
echo $replacement->add(1), "|", $replacement->label(), "\n";
