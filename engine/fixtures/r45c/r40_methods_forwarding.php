<?php
class Worker {
    public function show($first, $second) { echo $first; echo $second; }
    public static function staticShow($first, $second) { echo $first; echo $second; }
}
$worker = new Worker();
call_user_func_array([$worker, 'show'], ['second' => 'B', 'first' => 'A']);
call_user_func_array('Worker::staticShow', ['first' => 'C', 'second' => 'D']);
