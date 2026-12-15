<?php
function yes(true $value): true { return $value; }
function no(false $value): false { return $value; }
var_dump(yes(true), no(false));
