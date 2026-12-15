<?php
var_dump(is_iterable([]));
var_dump(is_iterable([1, 2, 3]));
var_dump(is_iterable('hello'));
var_dump(is_countable([1]));
var_dump(is_countable(17));
var_dump(is_countable(null));
