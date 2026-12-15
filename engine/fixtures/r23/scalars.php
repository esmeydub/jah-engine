<?php
var_dump(is_null(null), is_null(false), is_bool(false), is_bool(0));
var_dump(is_int(1), IS_INTEGER(-2), is_long(value: 3,), is_int('1'), is_int(true));
var_dump(is_float(1.5), is_double(-2.5), is_float(1), is_string("\0\xff"), is_string(null));
var_dump(is_array([]), is_array(''), is_object(new stdClass), is_object([]));
var_dump(is_scalar(true), is_scalar(2), is_scalar(2.5), is_scalar(''), is_scalar(null), is_scalar([]), is_scalar(new stdClass));
echo gettype(null), '|', gettype(false), '|', gettype(0), '|', gettype(0.5), '|', gettype(''), '|', gettype([]), '|', gettype(new stdClass), "\n";
echo get_debug_type(null), '|', get_debug_type(false), '|', get_debug_type(0), '|', get_debug_type(0.5), '|', get_debug_type(''), '|', get_debug_type([]), '|', get_debug_type(new stdClass), "\n";
