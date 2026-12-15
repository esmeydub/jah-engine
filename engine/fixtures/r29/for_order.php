<?php
function mark($tag){echo $tag;return false;}
for(mark("i"),$i=0;mark("t"),$i<3;$i++,mark("u")):
    if($i===1): continue; endif;
    echo "b";
endfor;
echo ":",$i;
