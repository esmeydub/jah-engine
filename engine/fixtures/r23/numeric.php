<?php
var_dump(is_numeric(0), is_numeric(-1.5), is_numeric(true), is_numeric(false), is_numeric(null), is_numeric([]));
var_dump(is_numeric('0'), is_numeric('001'), is_numeric('+12'), is_numeric('-0.25'), is_numeric('.5'), is_numeric('5.'), is_numeric('1E-3'));
var_dump(is_numeric(" \t-3.4e+10\r\n"), is_numeric('9223372036854775808'), is_numeric('1e999999'), is_numeric('1e-999999'));
var_dump(is_numeric(''), is_numeric(' '), is_numeric('+'), is_numeric('.'), is_numeric('1e+'), is_numeric('1x'), is_numeric('0x10'), is_numeric('1_000'), is_numeric('INF'), is_numeric('NAN'), is_numeric("12\0"), is_numeric("\xff1"));
