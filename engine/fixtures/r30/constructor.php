<?php
class Item {public $n;public $s;public function __construct($n=2*3,$s='a'.'b'){$this->n=$n;$this->s=$s;}}
$a=new Item();$b=new Item(s:'x');echo $a->n,'|',$a->s,'|',$b->n,'|',$b->s,"\n";
