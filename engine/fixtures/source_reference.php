<?php
$v = include $argv[1];
$t = gettype($v);
$s = match ($t) {
    'integer' => 'integer:' . $v,
    'double' => 'double:' . bin2hex(pack('E', $v)),
    'boolean' => 'boolean:' . (int)$v,
    'NULL' => 'NULL:null',
    'string' => 'string:' . strlen($v) . ':' . bin2hex($v),
    default => throw new Exception('Unsupported oracle result'),
};
fwrite(STDERR, $s . PHP_EOL);
