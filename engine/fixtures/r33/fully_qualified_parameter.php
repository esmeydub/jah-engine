<?php
namespace Consumer;
function isNull(?\stdClass $value): bool { return $value === null; }
var_dump(isNull(null), isNull(new \stdClass()));
