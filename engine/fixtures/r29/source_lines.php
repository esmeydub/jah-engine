<?php
if(true):
    echo __LINE__,":";
else:
    echo "bad";
endif;
for($i=0;$i<2;$i++):
    echo __LINE__,":";
endfor;
echo __LINE__;
