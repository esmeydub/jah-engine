<?php
abstract class A { abstract function f($x, $y = 0); } abstract class B extends A { abstract function f($x); }
