<?php
function ping(int $x = 3): int { return $x; }
class Demo { public static function work() { return 4; } public function run() { return 5; } private function hidden() {} }
var_dump(is_callable('ping'));
var_dump(is_callable('PING'));
var_dump(is_callable('missing'));
var_dump(is_callable('Demo::work'));
var_dump(is_callable('Demo::run'));
var_dump(is_callable('Demo::hidden'));
var_dump(is_callable(['Demo', 'work']));
var_dump(is_callable(['Demo', 'run']));
var_dump(is_callable([new Demo(), 'run']));
var_dump(is_callable([new Demo(), 'missing']));
var_dump(is_callable(17));
var_dump(is_callable([]));
