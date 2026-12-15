<?php
function make($v) { return fn($n)=>$v*$n; } $f=make(7); echo $f(6);
