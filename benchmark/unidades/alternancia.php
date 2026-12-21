<?php
class One { function add(&$s){$s+=1;} }
class Two { function add(&$s){$s+=2;} }
class Three { function add(&$s){$s+=3;} }
class Four { function add(&$s){$s+=4;} }
function streamItems($a, $b, $c, $d) {
    for ($i=0; $i<1000; $i++) {
        yield $a;
        yield $b;
        yield $c;
    }
    for ($i=0; $i<1000; $i++) { yield $d; }
}
$total=0;
foreach (streamItems(new One(),new Two(),new Three(),new Four()) as $obj) {
    $obj->add($total);
}
echo $total;
