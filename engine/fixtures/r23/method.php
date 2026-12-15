<?php
class ScalarInspector {
    public function kind($value) { return gettype($value); }
    public static function numeric($value) { return is_numeric($value); }
}
$o = new ScalarInspector;
echo $o->kind(2), '|', $o->kind('2'), '|', ScalarInspector::numeric('1.2'), "\n";
