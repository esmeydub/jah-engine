<?php
interface I {} interface J {}
class Result implements I, J {}
interface Base { function f(): I&J; }
class Derived implements Base { function f(): Result {} }
echo "intersection
";
