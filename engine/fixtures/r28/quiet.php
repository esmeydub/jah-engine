<?php
$o=new stdClass();$o->p=0;$n=null;
var_dump(isset($n?->p),empty($n?->p),$n?->p??4);
var_dump(isset($undefined?->p),empty($undefined?->p),$undefined?->p??5);
var_dump(isset($o?->missing),empty($o?->missing),$o?->missing??7);
var_dump(isset($o?->p),empty($o?->p),$o?->p??7);
var_dump(isset($n?->p,$o?->p));
var_dump(isset((($n?->p))->q),isset(($o?->p)));
