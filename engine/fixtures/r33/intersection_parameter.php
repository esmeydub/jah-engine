<?php
interface I {}
interface J {}
class Both implements I, J {}
function nameOf(I&J $value): string { return get_class($value); }
echo nameOf(new Both()), "\n";
