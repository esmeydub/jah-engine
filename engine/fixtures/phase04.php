<?php
declare(strict_types=1);
function emit(mixed $v): void {
    $kind = gettype($v);
    $payload = match ($kind) {
        'NULL' => 'null',
        'boolean' => (string)(int)$v,
        'integer' => (string)$v,
        'double' => bin2hex(pack('E', $v)),
        'string' => strlen($v) . ':' . bin2hex($v),
        default => throw new RuntimeException('unexpected type'),
    };
    echo $kind, ':', $payload, "\n";
}
foreach ([null, false, true, PHP_INT_MIN, PHP_INT_MAX, 0.0, -0.0, 1.5, INF, -INF] as $v) emit($v);
$s = "\x00\xffA";
$s .= "\x80\x00B";
$copy = $s;
$copy[2] = 'Z';
emit($s); emit($copy); emit('');
$a = [7, true];
$old = $a[0]; $a[0] = 9;
emit($old); emit(array_pop($a)); emit(array_pop($a));
