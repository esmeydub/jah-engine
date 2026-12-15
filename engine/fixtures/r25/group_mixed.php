<?php
namespace Lib {
    class F { public $x=7; }
    function F($x=2){return $x+1;}
}
namespace App {
    use Lib\{F as Thing, function F as Thing, const Unused};
    $o=new Thing;
    echo $o->x,'|',Thing(),'|',Thing::class,"\n";
}
