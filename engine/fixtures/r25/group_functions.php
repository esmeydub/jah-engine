<?php
namespace V\Lib {
    function one($a=2){return $a+1;}
    function two($a){return $a*2;}
}
namespace App {
    use function \V\Lib\{one as AddOne,two,};
    echo AddOne(),'|',two(4),'|',ADDONE(a:10),"\n";
}
