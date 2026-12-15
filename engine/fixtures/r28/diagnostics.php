<?php
class CamelCase {}
$n=null;
var_dump($n?->p->q);
var_dump($undefined?->p);
$o=new stdClass();$o->p=null;
var_dump($o?->p->q);
$c=new CamelCase();
var_dump($c?->missing);
$f=false;
var_dump($f?->p);
var_dump(isset($c?->missing),empty($c?->missing),$c?->missing??7);
var_dump($n?->p[0]);
