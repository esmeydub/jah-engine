<?php
function mark($label,$v){echo $label;return $v;}
if(mark("A",false)): echo "bad";
elseif(mark("B",true)): echo "Y";
elseif(mark("C",true)): echo "bad";
else: echo "bad";
endif;
if(false): echo "bad"; else: echo "Z"; endif;
if(true): echo "!"; endif;
