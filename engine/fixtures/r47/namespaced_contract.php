<?php
namespace N47; class Box {} $f=function(Box $x):Box{return $x;}; $o=new Box(); echo get_class($f($o));
