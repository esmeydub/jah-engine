<?php
$i = 0;
$suma = 0;
while ($i < 1000) {
    $suma = $suma + $i;
    $i = $i + 1;
}
echo 'Suma: ', $suma, '
';
return $suma;
