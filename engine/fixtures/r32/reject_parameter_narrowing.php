<?php
interface A { function f(?int $x); } class B implements A { function f(int $x) {} }
