<?php
gc_disable();
$a=10;$b=&$a;$c=$a;$b=20;
echo "alias:$a:$b:$c\n";
$x=new stdClass;$z=$x;$z->value=20;echo 'object:',$x->value,':',(int)($x===$z),"\n";
$y=new stdClass;$x->next=$y;$y->next=$x;
$wx=WeakReference::create($x);$wy=WeakReference::create($y);unset($z,$y);
gc_enable();gc_collect_cycles();echo 'reachable:',(int)($wx->get()!==null),':',(int)($wy->get()!==null),"\n";
unset($x);gc_collect_cycles();echo 'collected:',(int)($wx->get()===null),':',(int)($wy->get()===null),"\n";
