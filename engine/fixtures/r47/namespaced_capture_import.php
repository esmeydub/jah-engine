<?php
namespace N47; use \stdClass as Box; $v=42; $f=function(Box $o) use($v):int{return $v;}; $g=fn(Box $o):int=>$f($o); echo $g(new Box());
