<?php
namespace A;
function f(){ $s=<<<E
  <?php ?> namespace B;
  E;
  echo __NAMESPACE__,"|",__LINE__,"|",$s,"\n";
}
f();
