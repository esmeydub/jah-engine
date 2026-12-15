<?php
class A{private static function hidden($n){return $n+1;}public static function call($n){return A::hidden($n);}} echo A::call(5);
