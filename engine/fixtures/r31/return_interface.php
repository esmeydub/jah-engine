<?php
interface I{} class A implements I{} function make():I{return new A;} $a=make();var_dump($a instanceof I,get_class($a));
