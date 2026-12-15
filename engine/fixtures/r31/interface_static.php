<?php
interface I {static function make($x):int;}
final class C implements I {public static function make($x):int{return $x+2;}}
echo C::make(3);
