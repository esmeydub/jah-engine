<?php
class PrintVault{private $x=4;protected $y='secret';public int $u;public ?int $n=null;} $v=new PrintVault;print_r($v);$v->u=9;echo print_r($v,true);
