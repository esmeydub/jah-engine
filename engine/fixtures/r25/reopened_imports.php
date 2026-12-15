<?php
namespace A { function F(){return 1;} function G(){return 2;} }
namespace N { use function A\{F as H}; echo H(),'|'; use const PHP_INT_SIZE as X; echo X,"\n"; }
namespace N { use function A\{G as H}; echo H(),'|'; use const PHP_INT_MAX as X; echo X,"\n"; }
