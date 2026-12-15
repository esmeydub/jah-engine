<?php
$i=0;
while($i<3):
    $i++;
    try {
        try {echo $i;if($i===1):continue;endif;if($i===2):break;endif;}
        finally {echo "a";}
    } finally {echo "b";}
endwhile;
echo ":end";
