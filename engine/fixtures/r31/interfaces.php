<?php
interface Contract {function n(int $x): int;}
class Item implements Contract {public function n(int $x):int{return $x+1;}}
$a=new Item; var_dump($a instanceof Contract,$a instanceof Item,$a->n(3));
