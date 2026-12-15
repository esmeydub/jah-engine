<?php
$o=new stdClass();$o->x=7;$o->y='hello';$p=$o;$a=[$o,$p];echo print_r($a,true);$p->x=9;echo $o->x;
