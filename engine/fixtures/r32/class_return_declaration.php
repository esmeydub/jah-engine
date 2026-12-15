<?php
interface I { function f(): I; }
abstract class A implements I { function f(): I {} }
class B extends A {}
class C extends B { function f(): C {} }
echo "linked
";
