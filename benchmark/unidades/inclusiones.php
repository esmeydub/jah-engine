<?php
$path=__DIR__.'/fragmento.inc';
$total=0;
for ($i=0; $i<400; $i++) {
    $total += include $path;
}
echo $total;
