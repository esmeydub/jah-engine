<?php
if(true):
    if(false) {echo "bad";} else {echo "A";}
    if(false): echo "bad"; else: if(true): echo "B"; endif; endif;
else: echo "bad";
endif;
if(false) {} else if(true): echo "C"; endif;
