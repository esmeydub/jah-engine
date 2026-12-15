<?php
$binary = "a\0bc";
var_dump(str_contains($binary, "\0b"));
var_dump(str_contains('cat', ''));
var_dump(str_contains('cat', 'dog'));
var_dump(str_starts_with('prefix tail', 'prefix'));
var_dump(str_ends_with('prefix tail', 'tail'));
var_dump(str_starts_with('', ''));
var_dump(str_ends_with('anything', ''));
var_dump(str_contains(needle: 'b', haystack: 'abc'));
