<?php
namespace A {function f($x){if($x): echo __FUNCTION__; else: echo "N"; endif;}}
namespace B {
    use function A\f as callA;
    if(true): callA(true); endif;
    class C {public function run(){if(true): return __METHOD__; endif;return "N";}}
    $c=new C;echo ":",$c->run(),":",__NAMESPACE__;
}
