<?php
namespace V\Lib {
    class Box { public $v=3; public function value(){return $this->v;} }
    class Other { public $v=9; }
}
namespace App {
    use V\Lib\{Box as B, Other,};
    $b=new B; $o=new Other;
    echo $b->value(),'|',$o->v,'|',B::class,'|',Other::class,"\n";
}
