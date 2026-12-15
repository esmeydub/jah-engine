<?php
interface A { function f(): int; } interface B extends A { function f(): ?int; }
