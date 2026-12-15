<?php
$o=new stdClass();$p=new stdClass();$o->next=$p;$p->prev=$o;print_r([$o,$o]);
