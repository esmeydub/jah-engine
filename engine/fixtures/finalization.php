<?php
declare(strict_types=1);
class Resurrect {
    public static ?self $saved = null;
    public static int $calls = 0;
    public ?self $next = null;
    public function __destruct() { self::$calls++; self::$saved = $this; }
}
$a = new Resurrect(); $a->next = $a;
$w = WeakReference::create($a);
gc_collect_cycles();
echo 'reachable:', Resurrect::$calls, ':', (int)($w->get() !== null), PHP_EOL;
unset($a); gc_collect_cycles();
echo 'resurrect:', Resurrect::$calls, ':', (int)($w->get() !== null), ':', (int)(Resurrect::$saved !== null), PHP_EOL;
Resurrect::$saved = null; gc_collect_cycles();
echo 'retire:', Resurrect::$calls, ':', (int)($w->get() === null), PHP_EOL;
