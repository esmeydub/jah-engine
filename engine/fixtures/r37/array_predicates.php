<?php
var_dump(array_is_list([]));
var_dump(array_is_list([1, 2, 3]));
var_dump(array_is_list(['a' => 1, 0 => 2]));
var_dump(array_is_list([0 => 1, 2 => 3]));
var_dump(array_key_exists('01', ['01' => 7]));
var_dump(array_key_exists('0', [0 => 11]));
var_dump(array_key_exists('absent', ['present' => 9]));
var_dump(array_key_exists(key: 2, array: [0 => 5, 2 => 10]));
