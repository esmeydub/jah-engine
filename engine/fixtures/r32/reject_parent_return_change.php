<?php
interface I { function f(); } class A implements I { function f(): int {} } class B extends A { function f(): string {} }
