<?php
interface I {}
interface J {}
class Both implements I, J {}
class A {}
function names((I&J)|A ...$values): void {
    foreach ($values as $value) { echo get_class($value), "\n"; }
}
names(new Both(), new A());
names();
