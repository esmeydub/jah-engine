<?php
function scalar_record($v) {
    return match (gettype($v)) {
        'integer' => 'integer:' . $v,
        'double' => 'double:' . bin2hex(pack('E', $v)),
        'boolean' => 'boolean:' . (int)$v,
        'NULL' => 'NULL:null',
        'string' => 'string:' . strlen($v) . ':' . bin2hex($v),
        default => throw new Exception('Unsupported oracle result'),
    };
}
function record_value($v) {
    if (is_array($v)) {
        fwrite(STDERR, 'array:' . count($v) . "\n");
        foreach ($v as $k => $x) {
            fwrite(STDERR, (is_int($k) ? 'i:' . $k : 's:' . bin2hex($k)) . '=');
            record_value($x);
        }
    } else { fwrite(STDERR, scalar_record($v) . "\n"); }
}
record_value(include $argv[1]);
