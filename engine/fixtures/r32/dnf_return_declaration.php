<?php
interface I {} interface J {} interface K {}
class Result implements I, J {}
interface Base { function f(): (I&J)|K; }
class Derived implements Base { function f(): Result {} }
echo "dnf
";
